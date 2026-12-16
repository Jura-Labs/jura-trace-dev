---
title: "Jura Trace local REST API"
description: "What the local REST API on 127.0.0.1:8300 does today, checked against the source: how it starts, authentication, endpoints, request and response shapes, errors, limits, and the planned CLI exit-code contract."
last-updated: 15 December 2026
status: implemented in the desktop application (v1.0 onwards), in the headless jura-trace-api binary and in the jura CLI (v1.2.0 onwards).
---

# Jura Trace local REST API

The desktop application runs a REST API on `http://127.0.0.1:8300`. It calls
the same verification pipeline as the app's own Verify page, so a result from
the API is the result the app would show for the same file and mode.

This document describes the server as it is in the code today. Every
statement was checked against `src-tauri/src/api/` and the pipeline it calls
on 1 October 2026. Where the server behaves in a way that is surprising or
known to be wrong, this document says so rather than describing what it ought
to do. Changes are marked with the release that made them, for example
**(v1.2.0)** or **(v1.3.1)**, where they matter to a caller.

---

## Contents

- [Status at a glance](#status-at-a-glance)
- [How the server runs](#how-the-server-runs)
- [Authentication](#authentication)
- [Investigation modes](#investigation-modes)
- [Keeping a check out of history: `record`](#keeping-a-check-out-of-history-record)
- [Response envelope](#response-envelope)
- [Endpoints](#endpoints)
- [The verification result](#the-verification-result)
- [Errors](#errors)
- [Limits](#limits)
- [Schema as a public API contract](#schema-as-a-public-api-contract)
- [The `jura` CLI](#the-jura-cli)
- [Examples](#examples)
- [Related documents](#related-documents)

---

## Status at a glance

| | v1.1.0 | From v1.2.0 |
|---|---|---|
| Where it runs | Inside the desktop app, only while the app is open | Also as a separate `jura-trace-api` binary with no window |
| Address | `127.0.0.1:8300`, fixed | Same by default; `--port`, and an explicit opt-in to listen beyond loopback |
| Getting an API key | No supported way | Settings, API keys in the app, or `jura-trace-api keys add --name <label>`. See [Authentication](#authentication) |
| Configuration file | None. Nothing reads one | None planned |
| Readiness endpoint | None; use `GET /api/v1/health` | [`GET /api/v1/ready`](#checking-it-is-up) |
| Trust band in the response | None; computed only on screen | [`verdict`](#verdict) on every verification result |
| CLI | None | [`jura`](#the-jura-cli): `verify`, `version`, `auth`, with the exit codes below |
| Licence tier gate | None. Every installation runs the API | No change planned |

From v1.2.0 every installer includes `jura-trace-api` and `jura`
([CLI_QUICKSTART.md](CLI_QUICKSTART.md) says where). There is no
`jura-trace --api` flag and no TOML configuration in any released version.
Earlier versions of this document described both; they were never built.

---

## How the server runs

The API starts inside the desktop application's start-up, in `run()` in
`src-tauri/src/lib.rs`, when the application is built with the `api` Cargo
feature, which is on by default. It is not started any other way.

- **Address.** It binds to `127.0.0.1:8300`. The address is fixed in code
  (`src-tauri/src/api/mod.rs`, `start_server`), so it is not reachable from
  other machines and there is no setting that changes this.
- **Lifetime.** It stops when the application quits.
- **Port already in use.** If `8300` is taken, for example by a second copy
  of the app, the server logs a warning and does not start. The app carries
  on without it and nothing tells the user. A caller sees a refused
  connection. **(v1.2.0)** The headless binary makes a failed bind a fatal
  error.
- **The analysis sidecar.** Most detectors run in a Python sidecar that the
  app starts on a loopback port of its own (a random one in release builds). The API reaches it through the app;
  callers never talk to it directly. Until it has started, results come back
  [degraded](#response-envelope).
- **Swagger UI** is served at `http://127.0.0.1:8300/swagger-ui/` and the
  OpenAPI document at `http://127.0.0.1:8300/openapi.json`. The Swagger assets
  are compiled into the application, so the page makes no requests off the
  machine. Neither needs a key.

### Checking it is up

```bash
curl -s http://127.0.0.1:8300/api/v1/health
```

```json
{
  "status": "ok",
  "version": "1.1.0",
  "sidecarAvailable": true,
  "uptimeSeconds": 412,
  "keylessLocal": false
}
```

`status` is always `"ok"` when the server answers. `sidecarAvailable` is
`false` while the sidecar is still starting and whenever it is unreachable;
results produced while it is `false` are degraded. This response is **not**
wrapped in the [envelope](#response-envelope).

`health` asks the sidecar over HTTP on every call and can take seconds, so it
is the wrong thing to poll. **(v1.2.0)** `GET /api/v1/ready` answers from
state the server already holds, needs no key, and is safe to poll:

```bash
curl -s http://127.0.0.1:8300/api/v1/ready
```

```json
{
  "data": {
    "server": "ready",
    "sidecar": "ready",
    "sidecarSince": "2026-11-02T09:14:07Z",
    "sidecarPort": 51873,
    "detail": null,
    "keylessLocal": false
  },
  "apiVersion": "1.0",
  "degraded": false
}
```

| `sidecar` | Meaning |
|---|---|
| `starting` | Started, not yet answering. Verifications run with reduced detectors |
| `ready` | Answering |
| `absent` | None running: not found, not asked for, or stopped by the app's power saver until the next verification |
| `failed` | Its process exited. The state changes within about a second of the exit |

`sidecarSince` is when it entered that state, or `null` when there is no
time to give. `detail` is a sentence when the state needs explaining,
otherwise `null`. `degraded` is `true` unless `sidecar` is `ready`. The
status is always `200`; read the body.

---

## Authentication

Every endpoint except `GET /api/v1/health`, `GET /api/v1/ready` (v1.2.0),
`/openapi.json` and `/swagger-ui/` needs an API key:

```
Authorization: Bearer jt_<key>
```

The `jt_` prefix is required. Keys are stored as SHA-256 hashes in the app's
SQLite database; the raw key is shown once, at creation, and never again.
A missing, malformed, unknown or revoked key gets `401` with the code
`Unauthorized`. **(v1.3.0)** The body also has a `reason`, `missing_key`,
`malformed_key`, `unknown_key` or `revoked_key`, and a message that says what
to do. Branch on `code` and `reason`, not on `message`.

### Getting a key

From v1.2.0 there are two ways, and neither needs a key already:

- **In the app:** Settings, API keys. Type a name and choose Create key. The
  key is shown once.
- **In a terminal:** `jura-trace-api keys add --name <label>` writes a key to
  the same database the app uses (or the one given with `--db`), prints the
  key and nothing else on standard output, and exits. Messages go to standard
  error, so a script can capture the key:

  ```bash
  export JURA_API_KEY=$(jura-trace-api keys add --name ci)
  ```

  To make a key for `jura` and store it in the OS keyring without it
  appearing on screen, on any system: `jura auth setup` (it runs
  `jura-trace-api keys add` and reads the key from its output; see
  [The `jura` CLI](#the-jura-cli)). The pipe does the same on macOS and
  Linux:

  ```bash
  jura-trace-api keys add --name my-laptop | jura auth set-key -
  ```

A lost key cannot be shown again. Make a new one, give it to the program
that used the old one, then revoke the old one.

Until v1.3.0 the app also made a key named `bootstrap` at every start when
no key was active. Its value was never shown or stored, so it could not be
used. v1.3.0 no longer makes it, and revokes an existing one when it
upgrades the database (schema version 13). The row stays in the list,
marked revoked.

`POST /api/v1/auth/keys` creates keys too, but itself needs a key.
`/swagger-ui/` describes every route and needs no key.

### Managing keys

With a key, keys can be created, listed and revoked through the
[`/api/v1/auth/keys` endpoints](#key-management). There is no endpoint to
change a key's rate limit or scope after creation.

### Key scope (v1.3.1)

Every key has a scope, `full` or `check`.

| Scope | May use |
|---|---|
| `full` | Every route. All keys made before v1.3.1 are `full`, and it is the default for a new key |
| `check` | `POST /api/v1/verify` and `POST /api/v1/verify/batch` only (`/api/v1/health` and `/api/v1/ready` need no key) |

A `check` key gets `403` `OutOfScope` on every other route, including
`/api/v1/verify/url`, signing, fingerprints, `/api/v1/stats` and the
`/api/v1/auth/keys` routes, so it cannot make, list or revoke keys. The
refusal comes before the upload is read. The list of routes a `check` key
may use is an allow list: a route added later is refused to it until it is
added on purpose. A key whose stored scope this version does not know is
refused on every route.

Make a `check` key for a program that only needs to check files, with
`POST /api/v1/auth/keys` and `"scope": "check"` (see
[Key management](#key-management)). The app's Settings and
`jura-trace-api keys add` still make `full` keys.

Scope is stored in the database (schema version 14; 15 adds the bound
origin of a paired extension). Older builds do not
recognise check keys: an older Jura Trace opening the same database keeps
every key, and `full` keys work as before, but a `check` key is refused
`401` there. It never gets more access than it has here.

### Using the API without a key (v1.3.0)

Keyless local access is **off by default**. When it is on, a program on
this computer can check files without a key. Turn it on in the app with
Settings, API keys, **Let programs on this computer use the API without a
key**, or start the headless server with any of:

```bash
jura-trace-api serve --no-key-local
JURA_API_NO_KEY_LOCAL=1 jura-trace-api
```

or set `"api_keyless_local": true` in the app's `config.json` (the same
file the Settings switch writes; `jura-trace-api` reads it when it uses the
app's data folder, not with `--db` or `--ephemeral`). The headless server
prints `KEYLESS LOCAL ACCESS IS ON` on stderr at start-up, and the desktop
app writes a warning to its log.

**What it opens.** Any program on this computer, and any other user account
on it, can then check files through the API. Loopback is shared by every
account on a computer, so a key is the one thing that tells your programs
apart from someone else's. Leave it off on a shared computer.

**What works without a key:**

| Route | Without a key, when keyless access is on |
|---|---|
| `POST /api/v1/verify` | Yes. Not saved to History (see below) |
| `POST /api/v1/verify/batch` | Yes. Not saved to History |
| `GET /api/v1/health`, `GET /api/v1/ready` | Yes (they never needed a key) |
| `POST /api/v1/verify/url` | **No.** It makes this computer fetch an address on the internet, which no network setting switches off, so it keeps the key |
| `POST /api/v1/protect/sign`, `/protect/fingerprint`, `/protect/watermark/*` | **No** |
| `/api/v1/auth/keys` (all methods), `GET /api/v1/stats` | **No** |

A request with an `Authorization` header is treated as before: a valid key
has full access, and a wrong key gets `401` even when keyless access is on.

**Two rules for a keyless request:**

1. It must send an `X-Jura-Client` header naming your program (any
   non-empty value), and no `Origin` or `Sec-Fetch-Site` header. A web page cannot add a custom header without a CORS
   preflight, which the server refuses, so this header is how the server
   tells a program from a page. Without it the answer is `403`
   `ClientHeaderRequired`. The `jura` CLI sends it on every request.
2. It is never saved to History. `record` defaults to `none`, and
   `record=history` is refused with `403` `KeyRequired`.

```bash
curl -s -X POST -H "X-Jura-Client: my-script" \
  -F "file=@photo.jpg" http://127.0.0.1:8300/api/v1/verify
```

```python
requests.post("http://127.0.0.1:8300/api/v1/verify",
              headers={"X-Jura-Client": "my-script"},
              files={"file": open("photo.jpg", "rb")})
```

**Finding out whether it is on.** `GET /api/v1/health` has `keylessLocal`
(`true` or `false`), and so does `data` in `GET /api/v1/ready`. Neither
needs a key. The `jura` CLI reads `/ready` when it has no key: if
`keylessLocal` is `true` it checks the file without one; otherwise it stops
with the usual "no API key" message (exit 3). `jura verify --url` and
`jura sign` still need a key.

Each keyless request is written to the log at info level with the method,
the path and the `X-Jura-Client` value. File names and contents are not
logged.

### Requests from web pages (v1.3.0)

The API refuses requests that a web page sends, with or without a key:

- A `Host` that is not `localhost`, `127.0.0.1` or `[::1]` (with any port)
  gets `403` `HostNotAllowed`. This blocks DNS rebinding.
- An `Origin` header gets `403` `OriginNotAllowed`, unless it is the API's
  own origin (the Swagger UI it serves) or an origin you allowed. `Origin:
  null` is always refused.
- A `Sec-Fetch-Site` header other than `none` or `same-origin` gets `403`
  `CrossSiteRequest`, unless the `Origin` is one you allowed.

The `jura` CLI, curl, Python `requests` and other programs send none of
these headers and are not affected. **Change for API users:** until v1.3.0
the server answered requests from browser pages on `localhost:1420` and
`localhost:8300` with CORS headers. A browser-based client now gets `403`.
To allow one, name its origin with `jura-trace-api --allow-origin
https://tool.example` (repeatable) or `JURA_API_ALLOW_ORIGINS` (comma
separated; read by the desktop app too). An allowed origin still needs a
key: keyless access never applies to a request from a browser.

### Paired browser extensions (v1.3.1)

A browser extension's origin (`moz-extension://<id>` in Firefox,
`chrome-extension://<id>` in Chrome, Edge, Brave and Opera) can never be
allowed with `--allow-origin` or `JURA_API_ALLOW_ORIGINS`. It is accepted
only with the `check` key bound to that exact origin when the extension
was paired, and only on `POST /api/v1/verify`, `POST /api/v1/verify/batch`
and `GET /api/v1/ready`. Any other request from an extension origin gets
`403` `OriginNotAllowed`: no key, an unknown or revoked key, a full key, a
check key that is not bound, a key bound to another extension, or a route
outside those three. A request that passes is not held to the
`Sec-Fetch-Site` rule, as for an origin you allowed.

A paired key is treated as a paired client whether or not the request
carries its origin: uploads are limited to 50 MB (`413` `PayloadTooLarge`),
and a check is never saved to History. The default is `none`, and
`record=history` is refused with `403` `HistoryNotAllowed`. Whether a
paired extension's checks are kept is for the person at the computer to
decide: it is planned as a setting made in the app for each pairing and
stored with the key, never something the extension asks for.

**The binding guards the origin, not the key.** It stops another extension
or a web page from using the API. It does not stop a program on this
computer: a bound key sent with no `Origin` header works from any local
program (curl, a script), with the same limits (check routes only, 50 MB,
nothing saved). Treat a paired key like any other key, and revoke it if it
may have been copied.

The rule above is written to the Origin an extension is expected to
send; it has not yet been checked against real browsers.

#### Pairing (v1.3.1)

Nothing on screen in this release starts pairing: the app has the
commands for it, and the Settings screen comes in a later release with the
extension. What follows is the API that screen and the extension will use.

A bound key is made by pairing. In the planned flow, the person at the
computer starts pairing in the Jura Trace desktop app, which shows a code
such as `7KQ2-M9XD`. They type the code into the extension, and the
extension sends it:

```http
POST /api/v1/pair HTTP/1.1
Host: 127.0.0.1:8300
Origin: moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90
Content-Type: application/json

{"code": "7KQ2-M9XD", "name": "Firefox on the office laptop"}
```

The answer is `201` with the key, shown once, and `Cache-Control: no-store`:

```json
{
  "key": "jt_<64 hex characters>",
  "keyId": "…",
  "name": "Firefox on the office laptop",
  "scope": "check",
  "boundOrigin": "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
  "rateLimit": 100
}
```

The key is a `check` key bound to the request's `Origin` header, never to
anything in the body. From then on it follows the rules above. `name` is
optional (at most 64 characters, control characters removed); without it
the name is "Firefox extension" or "Browser extension".

| Rule | Value |
|---|---|
| Code | 8 characters from `0123456789ABCDEFGHJKMNPQRSTVWXYZ` (40 bits), shown as two groups of four. Case, hyphens and spaces are ignored; `O` is read as `0`, `I` and `L` as `1` |
| Life | 5 minutes, held in memory only. Starting pairing again replaces the live code; restarting the app ends it |
| Use | Once. A right code is spent at once, so two requests with it make one key |
| Wrong codes | `403` `PairingCodeWrong`. A missing, empty or unreadable `code`, and a body over 4 KB, count as wrong |
| Limit | 5 wrong codes in any minute, for all callers together. The sixth attempt, right or wrong, is `429` `TooManyAttempts` with `Retry-After`, and the code is not compared. The limit never cancels the code, and starting pairing again clears the count |
| Body | `Content-Type: application/json` only. Any other type is refused as a wrong code (`403` `PairingCodeWrong`) and is not counted, so a sender on another origin would need a preflight, which is refused |
| Pairing again | A new key for an origin revokes the keys that origin was given before |
| Who may send it | A request with no `Authorization` header, by `POST`, from a well-formed `moz-extension://` or `chrome-extension://` origin, while a code is live |

**With no code live the route does not exist.** Before pairing starts,
after the code is spent or has expired, and for any caller other than the
one in the last row, `/api/v1/pair` answers exactly as a path with no
route: `404` with an empty body from a program, `403` `OriginNotAllowed`
from an extension or a web page. Callers refused this way do not count
against the limit. Codes and keys are never written to the log.

The headless `jura-trace-api` has no way to start pairing, so there the
route never exists. The desktop app has three commands (start pairing,
list paired clients, revoke a paired client); the screen for them in
Settings comes in a later release, with the extension. Until then a paired
key can be revoked like any other key (`DELETE /api/v1/auth/keys/{keyId}`
or Settings, API keys).

**What the code guards.** Any program on this computer can send any
`Origin` it likes, so the origin binding does not stop a local program
from pairing. The code does: it is shown only in the app, to the person at
the computer, and 40 bits against at most 5 guesses a minute for the 5
minutes a code lives leaves less than one chance in 40 thousand million
of a guess landing.

---

## Investigation modes

The mode decides which detectors run. It is sent as a multipart form field
named `mode` on the upload routes, or a JSON field `mode` on
`/api/v1/verify/url`. **(v1.2.0)** It may be sent as a query parameter
instead, on all three verify routes.

| Value | Runs | Notes |
|---|---|---|
| `quick` | EXIF and C2PA only; the sidecar is not called | `fast` is accepted as a synonym |
| `standard` | Adds the core sidecar detectors | |
| `deep` | The full automatic detector set | `archival` is accepted as a synonym; it was retired on 22 April 2026 and runs exactly what `deep` runs |

Three behaviours a caller needs to know:

1. **The default depends on the route.** With no `mode`, `POST
   /api/v1/verify` and `POST /api/v1/verify/batch` run `deep`, but `POST
   /api/v1/verify/url` runs `standard`. Send `mode` explicitly.
2. **In v1.1.0, unrecognised values become `standard` without an error.**
   That includes case variants: `Deep` or `DEEP` runs `standard`. **(v1.2.0)**
   A value that is not one of the five above, in lower case, is refused with
   `400 InvalidParameter`. The mode actually used is returned in the result's
   `mode` field.
3. **In v1.1.0, `mode` as a query parameter is ignored.** `POST
   /api/v1/verify?mode=deep` runs the route default. Earlier versions of this
   document used that form in every example. **(v1.2.0)** The query parameter
   is read. If the query and the body both carry a mode they must be the same
   value; if they differ the request is refused with `400 InvalidParameter`.

## Keeping a check out of history: `record`

**(v1.3.0)** The three verify routes take an optional `record` parameter that
says what is kept of the check. Send it as a query parameter, or as a form
field on the upload routes or a JSON field on `/api/v1/verify/url`. If both
are sent they must be the same value.

| Value | What is kept |
|---|---|
| `history` | The default, except for a key paired with a browser extension (v1.3.1), which cannot use it (`403` `HistoryNotAllowed`). The check is written to Verify history, and the audit log records the file's path and the detector scores, as before |
| `none` | No Verify history row. The audit log keeps one line saying a check was made through the API, with the mode and nothing else: no file name, path, hash, score or finding. Nothing of the file is kept: no thumbnail and no copy. The uploaded or downloaded file is deleted when the check ends, as with `history` |

Use `none` for checks a person has not chosen to keep, such as those sent by
a browser extension or a phone app. The result returned is the same either
way. A check made with `none` is not counted in `totalVerifications` from
`GET /api/v1/stats`. Any other value, including `None` in capitals, is
refused with `400 InvalidParameter` before the file is analysed.
Servers before v1.3.0 ignore the parameter and keep every check, so a caller
that depends on it should check the server version from
`GET /api/v1/health` first.

---

## Response envelope

Successful responses from every endpoint except `health` and
`protect/sign` are wrapped:

```json
{
  "data": { "...": "the endpoint's result" },
  "apiVersion": "1.0",
  "degraded": false
}
```

- `apiVersion` is the version of this envelope, currently always `"1.0"`. It
  is not the application version; that is `data.provenance.engineVersion` on
  verification results.
- `degraded` is a boolean. There is no reason field.

### What `degraded` means

On `POST /api/v1/verify`, `POST /api/v1/verify/url` and each item of
`POST /api/v1/verify/batch`, `degraded` is `true` when either holds:

- the content is an image, the mode is not `quick`, and neither the ELA nor
  the deepfake classifier produced a result. In practice that means the
  sidecar was not available;
- a detector that was asked for errored or timed out. Since v1.3.0 the
  result names it in `data.failedDetectors`.

A degraded response is still `200` with real results from the detectors that
did run, and its `overallTrust` and `verdict` are computed from those alone.
A detector in `failedDetectors` was not checked; its absence says nothing
about the file.

`failedDetectors` uses the `detectorsRun` ids, plus `dct` and `fourier`,
which run in deep mode but are not listed in `detectorsRun`. It is an empty
list when everything that was asked for came back. A codec the detector is
not calibrated for (ELA on a non-JPEG) and an optional model that is not
installed are not failures.

Before v1.3.0 the batch rule left out the image check, so a non-image batch
item could be reported as degraded. All three routes now use the same
rule.

---

## Endpoints

All paths are under `http://127.0.0.1:8300`. Upload routes take
`multipart/form-data`; the others take and return `application/json`.

| Method and path | Purpose |
|---|---|
| `GET /api/v1/health` | Liveness and sidecar status (no key) |
| `GET /api/v1/ready` | **(v1.2.0)** Sidecar state from the server's own record, cheap to poll (no key) |
| `POST /api/v1/verify` | Verify one uploaded file |
| `POST /api/v1/verify/url` | Download a URL and verify it |
| `POST /api/v1/verify/batch` | Verify up to 20 uploaded files |
| `POST /api/v1/protect/sign` | Add C2PA Content Credentials to a file |
| `POST /api/v1/protect/fingerprint` | Perceptual hashes of an image |
| `POST /api/v1/protect/watermark/embed` | Not available. `503` in v1.1.0; **(v1.2.0)** the route is gone, `404` |
| `POST /api/v1/protect/watermark/extract` | Not available. `503` in v1.1.0; **(v1.2.0)** the route is gone, `404`; **(v1.3.0)** removed. Marks are read by the verify routes (`watermarkCheck`) |
| `GET /api/v1/stats` | Counts from the local database |
| `POST /api/v1/pair` | **(v1.3.1)** Pair a browser extension with a code shown in the app (no key). Exists only while a code is live; see [Pairing](#pairing-v131) |
| `POST /api/v1/auth/keys` | Create a key |
| `GET /api/v1/auth/keys` | List keys |
| `DELETE /api/v1/auth/keys/{keyId}` | Revoke a key |
| `GET /openapi.json` | OpenAPI document (no key) |
| `GET /swagger-ui/` | Swagger UI (no key) |

### POST /api/v1/verify

Multipart fields:

| Field | Required | Notes |
|---|---|---|
| `file` | yes | The media file. The type is detected from its content, not its name |
| `mode` | no | See [modes](#investigation-modes). Default `deep` |
| `record` | no | **(v1.3.0)** `history` (default) or `none`. See [`record`](#keeping-a-check-out-of-history-record) |

Other fields are ignored. Returns the envelope with a
[verification result](#the-verification-result) in `data`.

| Status | When |
|---|---|
| `200` | Analysed. Includes degraded results and low trust scores |
| `400` | No `file` field, an empty file, or malformed multipart. `BadRequest` for all three in v1.1.0; **(v1.2.0)** `MissingField`, `EmptyFile` and `BadRequest` respectively, plus `InvalidParameter` and `UnsupportedParameter`. **(v1.3.1)** `BadRequest` also for an image over the pixel limit (20,000 pixels on a side, or 178,956,970 pixels in total); the message gives its size and the limit, and `jura` exits 1 |
| `401` | Key problem |
| `413` | **(v1.2.0)** `PayloadTooLarge`: the body is over 200 MB. v1.1.0 answers `413` with no JSON body |
| `422` | The file could not be read or processed (`FileSystem`, `C2pa`). **(v1.2.0)** Also `UnsupportedFormat`, for content that is not an image, video, audio or document type the pipeline analyses; v1.1.0 answers `200` with `contentType: "unknown"` and a score no detector stands behind. **(v1.3.0)** Among documents only PDF is analysed: DOCX, ODT, EPUB, RTF and Office spreadsheets and presentations are `UnsupportedFormat` |
| `429` | Rate limit |
| `500` | Internal failure |
| `503` | The analysis service failed in a way the pipeline could not degrade around (`ServiceUnavailable`) |

### POST /api/v1/verify/url

JSON body:

```json
{ "url": "https://example.org/photo.jpg", "mode": "deep" }
```

`mode` is optional. **(v1.3.0)** So is `record`, which may be added to the same body; see
[`record`](#keeping-a-check-out-of-history-record).

The server downloads the URL itself, then verifies it as above. Only `http`
and `https` are accepted. A URL whose host is written as a loopback or
private address (`localhost`, `127.0.0.1`, `10.x`, `192.168.x`, `172.16.x` to
`172.31.x`, `169.254.x`) is refused with `400`, and each redirect, up to five,
is checked the same way. In v1.1.0 the check reads the host as written and
does not resolve it, and it misses IPv6 forms such as `[::1]`, so it is not a
complete guard against reaching local services. **(v1.2.0)** IPv4 and IPv6
addresses are parsed, not matched as text, and a hostname is looked up: if it
resolves only to local or private addresses the URL is refused, and the
download connects to the addresses that were checked. Two limits remain. A
name that does not resolve on this machine is passed to the HTTP client,
because behind a proxy only the proxy resolves public names. And on a
redirect the new host is checked but could change its answer before the
connection.
The download times out after 30 seconds.
Default mode **`standard`**. Statuses as for `POST /api/v1/verify`.

### POST /api/v1/verify/batch

Multipart fields: one or more files, each in a field named `files` (a field
named `file` is also accepted), an optional `mode` (default `deep`) and
**(v1.3.0)** an optional `record` (default `history`), both applied to all of
them.

- At most **20** files per request; more is `400`. Empty file parts are
  skipped.
- Files are verified **one after another**, not in parallel.
- One file failing does not fail the request. **(v1.2.0)** That includes a
  file of an unsupported type, which fails alone with its reason in `error`.
  **(v1.3.1)** An image over the pixel limit (20,000 pixels on a side, or
  178,956,970 pixels in total) also fails alone, with its size and the limit
  in `error`, and the files after it are still checked. The response shape
  is unchanged.

```json
{
  "data": {
    "items": [
      {
        "filename": "a.jpg",
        "success": true,
        "result": { "...": "verification result" },
        "error": null,
        "degraded": false
      },
      {
        "filename": "b.bin",
        "success": false,
        "result": null,
        "error": "...",
        "degraded": false
      }
    ],
    "total": 2,
    "succeeded": 1,
    "failed": 1
  },
  "apiVersion": "1.0",
  "degraded": false
}
```

Items are in upload order. The envelope's own `degraded` is always `false`
here; read each item's flag, with the caveat under
[What `degraded` means](#what-degraded-means).

### POST /api/v1/protect/sign

Adds a C2PA manifest to the uploaded file, signed with the installation's
local certificate (the per-install Sovereign mode), with the action
`c2pa.created`.

| Field | Required | Notes |
|---|---|---|
| `file` | yes | The file to sign. **(v1.3.0)** JPEG, PNG, TIFF or WebP, the formats in Jura Trace's C2PA conformance listing. Before v1.3.0 the route also signed AVIF, HEIC, HEIF, MP4, QuickTime, WAV and MPEG audio |
| `creator_name` | yes | Creator or rights holder |
| `made_with` | yes | **(v1.3.0)** How the signer says the content was made: `capture` (camera or scanner, no AI), `digital_creation` (people using software, no AI), `ai_assisted` (people with help from AI) or `ai_generated`. Written as the IPTC digital source type. Before v1.3.0 the route always wrote `digitalCapture` |
| `model` | no | **(v1.3.0)** The AI tool or model, for `ai_assisted` and `ai_generated`; ignored otherwise. Trimmed, at most 80 characters |
| `license` | no | SPDX licence identifier |
| `timestamp` | no | **(v1.2.0)** `yes` or `no`: whether the signature carries a trusted timestamp. Only needed in Standard network mode when nobody has chosen; it answers for this request and is not remembered. One that contradicts a choice already made is `400 InvalidParameter` |

On success the response is the signed file itself, **not** JSON, as
`application/octet-stream` with `Content-Disposition: attachment;
filename="<name>_signed.<ext>"`.

| Status | When |
|---|---|
| `200` | Signed file in the body |
| `400` | Missing `file`, `creator_name` or **(v1.3.0)** `made_with`, an empty file, or an unknown `made_with` value |
| `409` | `TimestampChoiceRequired`: the app is in Standard network mode and nobody has yet chosen whether signatures should carry a trusted timestamp. The API cannot ask, so it refuses. Send `timestamp` (v1.2.0), sign once in the app, or set it in Settings, Network Access, then retry |
| `422` | `C2pa`: signing failed, for example the certificate. **(v1.3.0)** `UnsupportedFormat`, before the other fields are checked, for a PDF ("Jura Trace does not sign or watermark PDF files.") or any format other than JPEG, PNG, TIFF and WebP ("Jura Trace signs JPEG, PNG, TIFF and WebP images only."). The format is read from the file's bytes, not its name |

### POST /api/v1/protect/fingerprint

Multipart field `file`, an image. Returns three 64-bit perceptual hashes as
16-character hex strings:

```json
{
  "data": {
    "hashes": [
      { "algorithm": "aHash", "hashHex": "f0e0c0a080604020" },
      { "algorithm": "dHash", "hashHex": "..." },
      { "algorithm": "pHash", "hashHex": "..." }
    ]
  },
  "apiVersion": "1.0",
  "degraded": false
}
```

A non-image is `422 UnsupportedFormat`; an image that cannot be hashed is
`422 FingerprintFailed`.

### POST /api/v1/protect/watermark/embed and /extract

Invisible watermarking was withdrawn before v1.0. In v1.1.0 both routes
exist, both return `503 ServiceUnavailable`, and both are listed in the
OpenAPI document with their former fields. **(v1.2.0)** They are compiled
out: the paths return `404` and the OpenAPI document does not list them.
**(v1.3.0)** The extract route is deleted; a mark is read by the verify
routes and reported as [`watermarkCheck`](#watermarkcheck). The embed route
is kept behind the `watermark` Cargo feature, which is off, and answers
`503` when it is on.

### GET /api/v1/stats

```json
{
  "data": {
    "totalAssets": 42,
    "totalVerifications": 18,
    "totalFingerprints": 38,
    "c2paSignedCount": 12
  },
  "apiVersion": "1.0",
  "degraded": false
}
```

### Key management

**`POST /api/v1/auth/keys`**, JSON body `{ "name": "CI pipeline", "rate_limit": 100, "scope": "check" }`.
`name` must not be empty; `rate_limit` is requests per minute, default 100,
minimum 1. The request fields are **snake case**, unlike every response: the
request type is not renamed, so a body sending `rateLimit` gets the default
of 100. **(v1.3.1)** `scope` is `full` (the default) or `check`; see
[Key scope](#key-scope-v131). Any other value gets `400`
`InvalidParameter` and no key is made. A server older than v1.3.1 ignores
`scope` and makes a `full` key, so read `scope` in the response. Response:

```json
{
  "data": {
    "keyId": "550e8400-e29b-41d4-a716-446655440000",
    "key": "jt_...",
    "name": "CI pipeline",
    "rateLimit": 100,
    "createdAt": "2026-10-01T12:00:00+00:00",
    "scope": "check"
  },
  "apiVersion": "1.0",
  "degraded": false
}
```

`key` is shown this once.

**`GET /api/v1/auth/keys`** returns `data` as a list of
`{ keyId, name, rateLimit, revoked, createdAt, scope }` (`scope` from
v1.3.1). Raw keys and hashes are never returned.

**`DELETE /api/v1/auth/keys/{keyId}`** revokes a key and returns
`{ "revoked": true }` in `data`. Requests with that key get `401` from then
on. An unknown `keyId` also returns `200`.

---

## The verification result

`data` on the verify routes, and `result` on batch items, is the same
`VerificationResult` the desktop app uses (`src-tauri/src/verify/types.rs`),
serialised in **camelCase**. Fields that do not apply are `null`, and some
are omitted when absent.

### Fields most callers need

| Field | Type | Meaning |
|---|---|---|
| `overallTrust` | number, 0 to 1 | The composite trust score. Higher means fewer concerns found. It is not a probability that the content is genuine. **(v1.3.0)** For a PDF (`verdict.ceilingApplied` is `documentMode`) it is not a measure of the file; show the band and no score |
| `mode` | string | The mode that actually ran: `quick`, `standard` or `deep` |
| `contentType` | string | `image`, `video`, `audio`, `document` or `unknown` |
| `sourceType` | string | `upload` for uploads; the URL route records its own value |
| `detectorsRun` | string[] | The detectors that produced a result for this file |
| `c2paValid` | boolean or null | `null` when the file carries no Content Credentials |
| `c2paManifest`, `c2paChain` | object or null | The active manifest, and the full chain including ingredients |
| `c2paReadError` | string, absent when unset | **(v1.3.0)** Why the Content Credentials could not be read, in plain English: for a PDF, a damaged file or more than one set of Content Credentials; for other files, a damaged manifest store, a check that could not run, or what happened to credentials kept online (see `c2paRemoteManifestUrl`). Absent when they were read or the file has none |
| `c2paRemoteManifestUrl` | string, absent when unset | **(v1.3.0)** The address a file points to for Content Credentials kept online, when it carries none itself. They are fetched in Enhanced mode only, and reported in `credentials`, not scored |
| `credentials` | object | **(v1.3.0)** One summary of the Content Credentials with a sentence ready to show; see below. `null` only on results stored before v1.3.0 |
| `exifAnalysis` | object or null | EXIF findings, each with a severity |
| `metadataFlags` | string[] | Short metadata warnings |
| `inputSha256` | string or null | SHA-256 of the bytes analysed |
| `provenance` | object | What produced this result; see below |

### `credentials`

**(v1.3.0)** A summary of the file's Content Credentials, so a caller does
not have to rebuild it from the `c2pa*` fields, which are unchanged. It
reports only: nothing in it feeds the score. Field names and values are
fixed for 1.x.

| Field | Type | Meaning |
|---|---|---|
| `state` | string | `none`: none in the file and none online. `valid`: read, and they pass validation. `invalid`: read, or found damaged, and they do not pass. `unreadable`: Jura Trace could not check them. `remoteNotFetched`: the file points to credentials kept online and Enhanced mode is off (or the server runs with `--ephemeral`, which has no Enhanced mode; `readError` then says so). `remoteUnavailable`: Enhanced mode is on and they could not be fetched |
| `signer` | string or null | `trustListed` (C2PA or interim trust list), `ownInstall` (this install's own local CA), `otherAnchor` (c2pa-rs accepted the signer but its chain matched neither list; does not count as evidence and gets the amber seal), `untrusted` (who signed cannot be confirmed). `null` when nothing was read |
| `remoteUrl` | string or null | Same as `c2paRemoteManifestUrl`. With `state` `valid` or `invalid` it means the credentials were fetched online: in v1.3.0 they are shown, not scored |
| `readError` | string or null | Same text as `c2paReadError` |
| `ingredients` | object or null | `count` (ingredient manifests behind the active one) and `notValid` (how many of those fail validation). `null` when nothing was read |
| `aiDeclared` | boolean | The credential or one of its ingredients says AI made or helped make the content. This is the signer's claim |
| `probablyStripped` | boolean | A JPEG photo with no credentials and no EXIF block, which is what a copy from a messaging app or platform looks like. Always `false` for PNG, WebP and other formats, which often never carried camera details |
| `signedAfterInterimFreeze` | boolean | **(v1.3.0, B7)** Same as `c2paManifest.signedAfterInterimFreeze`; see [`c2paManifest.trustSource`](#c2pamanifesttrustsource). `false` when nothing was read. Reporting only |
| `summary` | string | One or two plain-English sentences, ready to show. Signers' claims are attributed; only a trust-listed signer is named |

Only `signer` `trustListed` or `ownInstall` on credentials carried in the
file can count as positive evidence in the score, and the AI checks and
caps still apply.

### `c2paManifest.cawgIdentity`

**(v1.3.0)** Present on a manifest (the active one, or one in `c2paChain`)
only when it carries a CAWG identity assertion, which names the person or
organisation behind the content.

| Field | Type | Meaning |
|---|---|---|
| `status` | string | `notChecked`: Jura Trace holds no list of trusted identity issuers, so it cannot say whether the named identity is who it claims to be. `failed`: the identity assertion failed its own check, for example its signature does not match |
| `assertionCount` | number | How many identity assertions the manifest carries |
| `codes` | string[] | The `cawg.*` status codes c2pa-rs reported; omitted when there are none |

An identity never changes the manifest's `isValid` or the result's
`c2paValid`. This matches c2pa-rs, which keeps CAWG identity results out of
the manifest's validation state. Up to v1.2.0 an unchecked identity could make
`isValid` false.

### `c2paManifest.trustSource`

**(v1.3.0)** Which trust list vouches for the signer of the active manifest.
It is worked out after validation, by matching the signing certificate chain
against each list, so it never changes `isValid` or any validation code.
Absent on ingredients, when the file has no credentials, and when c2pa-rs
reported nothing about the signer's trust.

| Value | Meaning |
|---|---|
| `c2pa-trust-list` | The chain reaches the official C2PA trust list (signing or time-stamping list) |
| `interim-trust-list` | The chain reaches only the Interim Trust List, which closed in January 2026. Still trusted |
| `other` | c2pa-rs accepted the signer, but the chain matched neither list. Does not count as evidence |
| `none` | Not trusted (`signingCredential.untrusted`) |

**(v1.3.0, B7)** `c2paManifest.signedAfterInterimFreeze` is `true`, and
otherwise absent, when `trustSource` is `interim-trust-list`, the manifest
has a trusted time-stamp (`timeStamp.trusted` or `timeStamp.validated`
passed), and the time-stamp's time, `signedAt`, is on or after 1 January
2026, when the CAI froze the Interim Trust List. The CAI keeps interim
certificates valid for content signed before then and asks readers to show
later credentials apart, so the `credentials.summary` then adds: "Signed
after the Interim Trust List was frozen (1 January 2026); the CAI keeps
interim certificates valid for older content and asks readers to show them
apart." The signer stays trusted and the score does not change. Without a
trusted time-stamp nothing is said, because the signing time is then the
signer's own claim.

### `watermarkCheck`

**(v1.3.0)** The Jura Trace watermark check (TrustMark-Q, BCH_5). It
replaces `watermarkExtractResult`, which is no longer sent. `null` in quick
mode. A mark only counts when it matches something this result can show:
a `c2pa.soft-binding` for the same ID in the file's active manifest, or an
entry in the register of files marked on this computer.

| Field | Type | Meaning |
|---|---|---|
| `state` | string | `matched`: a mark was read and matches the credentials, the register or both. `notMatched`: a possible mark was read but matches neither, so it is not reported. `noMark`: the reader ran and found none. `notRun`: see `notRunReason` |
| `algorithm` | string | `com.adobe.trustmark.Q` |
| `inManifest` | boolean | The mark matches a soft binding in the active manifest. Read it together with `c2paValid`: anyone can write a binding into a manifest they sign themselves |
| `markId` | string | The 61-bit ID as 16 hex characters. Only when `matched` |
| `bitsCorrected` | number | Bits the error correction fixed. Only when `matched` |
| `register` | object | Only when the mark is in this computer's register: `markId`, `fileName` (the marked copy's file name, no path), `markedAt`, `signedAt` (if it was signed) and `hasCredentials` |
| `notRunReason` | string | `modelsUnavailable`, `unsupportedFormat` (not JPEG, PNG, TIFF, WebP or BMP), `sidecarUnavailable` or `readFailed` |

`notMatched` never carries the ID or the bits: an unchecked ID read from an
unknown file says nothing about it. The register details are for whoever
holds the computer that made the mark, so the API returns them only to a
caller with a key for that install. Exports made by the app (case ZIP, PDF,
verification record) carry only `state` and `inManifest`.

`detectorsRun` includes `watermark` when the reader ran (`matched`,
`notMatched` or `noMark`). The check never changes `overallTrust`, the
verdict or `degraded`.

### `declaredAiLabels`

**(v1.3.1)** AI labels the file carries about itself: the Chinese AI
content label (GB 45438-2025, written by Chinese generators and platforms)
and the IPTC 2025.1 AI fields. Image files only. **Absent** when none was
found, which is most files. **A missing key never means the file has no
label:** files over the 200 MB import limit are not read, and reading
stops when a 64 MB per-file work limit (for scanning and decompressing) is
used up, which only a very unusual file reaches. The label is read from the same file that was checked: the bytes read for the label are hashed and compared with `inputSha256`, and if the file changed during the check, no label is shown.

It reports only. Nothing in it feeds `overallTrust`, `verdict`,
`scoreCaps`, `metadataFlags`, `aiGenerator` or `detectorsRun`. A label is
plain text in the file's metadata: anyone can add, change or remove one,
so it says what the file claims, not how the image was made. A missing
label tells you nothing.

| Field | Type | Meaning |
|---|---|---|
| `labels` | object[] | One entry per place a Chinese AI label was found (at most 16); see below. Empty when only IPTC fields were found |
| `moreThanOneLabel` | boolean | More than one label was found. The standard allows one per file |
| `labelsDisagree` | boolean | Two readable labels give a different label value, maker or content number |
| `iptcAiFields` | object, absent when none | The IPTC 2025.1 AI fields from XMP; see below |

Each entry of `labels`:

| Field | Type | Meaning |
|---|---|---|
| `scheme` | string | `cnGb45438` |
| `foundIn` | string | `pngText`, `pngCompressedText`, `pngInternationalText` (PNG text chunks keyed `AIGC`), `pngAigcChunk` (a chunk of type `AIGC`), `pngOtherText` (a text chunk with another keyword), `exifUserComment`, `exifImageDescription`, `exifXpComment`, `xmp` (the TC260 namespace `http://www.tc260.org.cn/ns/AIGC/1.0/`, matched by URI, not prefix), `xmpOtherNamespace` (a property whose name contains `AIGC`), `jpegComment`, `jpegAppSegment` (any APPn segment that is not EXIF or XMP, APP11 included) |
| `foundInText` | string | The same, in plain English |
| `readable` | boolean | `false` when a label is there but could not be read. Its contents are then not reported |
| `labelValue` | string, absent when unset | The `Label` value: `1`, `2` or `3`. A numeric `Label` is given as a string. Any other value is not copied |
| `otherLabelValue` | object, absent when unset | A `Label` value that is not 1, 2 or 3: `{ "length": n }` only |
| `labelSays` | string, absent when unset | `made by AI` (1), `may have been made by AI` (2), `suspected of being made by AI` (3), or `not a standard label value` |
| `contentProducer`, `contentPropagator` | object, absent when unset | The maker and the sharing platform, **masked**; see below |
| `sharedByMaker` | boolean, absent when unset | `true` when the platform fields repeat the maker's (the label is as the generator wrote it); `false` when a sharing platform has written its own. Absent when the label has no platform fields |
| `produceId`, `propagateId` | object, absent when unset | The content numbers: `{ "length": n }` only |
| `reservedCode1`, `reservedCode2` | object, absent when unset | The integrity codes: `{ "length": n }` only. Their algorithm is not published, so Jura Trace cannot read or check them |
| `notes` | string[], absent when empty | `unusualLocation` (not a place the standard names), `notAStandardLabelValue`, `charactersOutsideStandardSet` (outside the printable ASCII set GB 45438 allows), `tooLarge`, `notReadable` |

`contentProducer` and `contentPropagator`:

| Field | Type | Meaning |
|---|---|---|
| `shown` | string | The value to show. For a standard code, the 18 identity characters are replaced by `*`. A name on the built-in list of AI tools and platforms is shown as written. Anything else is all `*` |
| `masked` | boolean | Part or all of the value is hidden |
| `form` | string | `standardCode` (27 characters in the TC260-PG-20252A layout), `name` (the name of an AI tool or platform on a fixed built-in list, `KNOWN_AI_NAMES` in `src-tauri/src/verify/ai_labels.rs`, matched case-insensitively; shown as written), `other` (anything else, including any name not on the list, which could be a person's: fully hidden, one `*` per character up to 32) |
| `subject` | string, absent when unset | For a standard code: `organisation` or `individual` |
| `service` | string, absent when unset | For a standard code: `generation` or `propagation` |
| `length` | number | Characters in the value as written |

A provider code can hold a company registration number or, for an
individual, a national ID, phone or passport number, and a free-text name
can be a person's. No personal data is sent: only codes in the standard
layout (masked), names on the built-in list and plain version numbers are
shown. The full value is never sent: not in the API response, the app's History, the Examination
Record, the PDF or the log.

`iptcAiFields`:

| Field | Type | Meaning |
|---|---|---|
| `foundIn` | string | `xmp` |
| `aiSystemUsed` | object, absent when unset | `Iptc4xmpExt:AISystemUsed`: `{ "shown": "...", "length": n }`. `shown` is there only when the value is a name on the same built-in list; otherwise length only |
| `aiSystemVersionUsed` | object, absent when unset | `Iptc4xmpExt:AISystemVersionUsed`: `{ "shown": "...", "length": n }`. `shown` is there only for a plain version number (digits and dots, an optional letter at the end, at most 16 characters) |
| `aiPromptInformation` | object, absent when unset | `{ "length": n }` only. The prompt is free text and is not copied |
| `aiPromptWriterName` | object, absent when unset | `{ "length": n }` only. A person's name, so it is not copied |

Where Jura Trace looks: the whole PNG chunk list (text chunks after the
image data included, compressed ones inflated up to a cap), EXIF
`UserComment` after its 8-byte character code (also `ImageDescription` and
`XPComment`), XMP in JPEG APP1 (extended XMP included), PNG `iTXt` and the
XMP packet of other formats, and JPEG comment and APPn segments. In places that can hold any text
(comments, APPn segments, other PNG text chunks, `ImageDescription`,
`XPComment`, and a `UserComment` that does not name the label), only an
object with the `AIGC` wrapper, or with `Label` and a maker field, counts,
and nothing there is reported as unreadable. No
published sample shows how one Chinese service writes its JPEG label in
APP11, so that case is covered only by the APPn scan.

### `verdict`

In v1.1.0 the band the app shows beside the score is computed in the
frontend and is **not** in the API response. **(v1.2.0)** Every verification
result carries it, computed once in `src-tauri/src/verify/verdict.rs`, and
the app's own screen and reports read the same field:

```json
"verdict": {
  "band": "uncertain",
  "score": 0.82,
  "ceilingApplied": "noPositiveAuthenticitySignal",
  "bandBoundaries": { "trusted": 0.7, "uncertain": 0.4 }
}
```

| `band` | On screen | When |
|---|---|---|
| `trusted` | High Trust | Score at or above 0.7 and no ceiling applies |
| `uncertain` | Uncertain | Score from 0.4 up to 0.7, or a higher score with a ceiling |
| `untrusted` | Low Trust | Score below 0.4 |
| `inconclusive` | Inconclusive | Image content where neither ELA nor the deepfake detector ran, at any score. For a PDF, see `documentMode` below |

`score` is `overallTrust` again. `ceilingApplied` is `null` when the band is
simply the score's band, and otherwise says why it is not:

| `ceilingApplied` | Meaning |
|---|---|
| `insufficientSignal` | The core image detectors did not run: the sidecar was unavailable, or the mode was `quick`. The band is `inconclusive` |
| `noPositiveAuthenticitySignal` | The score alone would be `trusted`, but nothing positive supports it: no camera MakerNote, no recognised camera make and model with clean EXIF, and no valid Content Credentials that count. Valid credentials count when they declare no `digitalSourceType`, or declare only camera captures (`digitalCapture`, `computationalCapture`); any other declared type, in any manifest of the chain, stops them counting |
| `credentialRejected` | **(v1.3.0)** The score alone would be `trusted`, but the file's own Content Credentials failed validation (`c2paValid` is `false`). An untrusted signer is not a failure. Applies whatever the other detectors found |
| `credentialPartlyUnsigned` | **(v1.3.0)** The score alone would be `trusted`, but the file's own Content Credentials leave part of the file outside the signature (`c2paManifest.unsignedBytes` is set). Applies whatever the other detectors found |
| `checksDidNotFinish` | **(v1.3.0)** The score alone would be `trusted`, but at least one check that was asked for did not finish, so the score was worked out without it. `failedDetectors` names them. High Trust needs every check to finish |
| `deepfakeInconclusive` | The score alone would be `trusted`, but the deepfake detector was inconclusive. **(v1.3.0)** Not applied to screenshots and documents (`contentTypeResult.aiDetectionSuitable` is `false`) |
| `deepfakeSynthetic` | The score alone would be `trusted`, but the deepfake detector judged the image synthetic. **(v1.3.0)** Not applied to screenshots and documents |
| `documentMode` | The file is a PDF. Its band comes from its Content Credentials alone, not from the score, and no score should be shown. AI declared, or credentials that fail validation, give `untrusted`. Valid credentials from a signer on a trust list give `uncertain` at most. Anything else (no credentials, a signer on no trust list, credentials that could not be read) gives `inconclusive`. Set on every PDF result. When the credentials could not be read, `c2paReadError` says so in plain English |
| `credentialsOnly` | **(v1.3.0)** The file is video or audio. Trace read its Content Credentials only and ran no AI or editing check on the picture or sound. The band follows the `documentMode` rule, and no score should be shown. Set on every such verdict, whatever the band |

A ceiling only ever lowers `trusted` to `uncertain`, or replaces the band
with `inconclusive`. Do not band `overallTrust` yourself: a score of 0.82 can
be `uncertain`, and a client that bands the number alone will disagree with
the app on those files. A band is a summary of evidence for a person to
weigh, not a finding that the content is genuine or false.

### `scoreCaps`

**(v1.3.0)** Caps that set `overallTrust`, each with the value (0.0 to 1.0)
it held the score to. A cap is listed only when it is the reason the score
is not higher; two caps at the same value are both listed. The list is
empty when no cap changed the score, and for anything that is not an image. Additive: results
from earlier versions have no `scoreCaps`.

```json
"scoreCaps": [{ "kind": "lowResolution", "value": 0.55 }]
```

| `kind` | Value | Meaning |
|---|---|---|
| `lowResolution` | 0.55 | Under 1 megapixel, or under 768 px on the shorter side |
| `deepfakeInconclusive` | 0.55 | The AI checks could not tell either way |
| `deepfakeSynthetic` | 0.25, 0.35 or 0.45 | The AI checks found patterns often seen in AI images (high, medium or low confidence) |
| `compositeEvidence` | 0.55 | Two regional checks both found signs of editing |
| `selfDeclaredAi` | 0.25 | The file's own metadata or credentials say it was made with AI |
| `selfDeclaredComposite` | 0.55 | The file's own metadata or credentials say parts of it were made or changed with AI |

`scoreCaps` explains the score; `verdict.ceilingApplied` explains the band.
They are separate: a capped score can still sit in its own band.

### Detector results

Each detector that ran has its own object, otherwise `null`: `elaResult`,
`noiseResult`, `copyMoveResult`, `deepfakeResult`, `clipResult`,
`nprResult`, `jpegGhostResult`, `segmentedElaResult`,
`shadowConsistencyResult`, `colourTemperatureResult`,
`spliceBoundaryResult`, `dctAnalysisResult`, `fourierAnalysisResult`,
`platformFingerprintResult`, `contentTypeResult`, `inputQuality`,
`filenameAnalysis`, `pdfProvenance`, `thumbnailCheck`, `imageMetadata`.
`platformFingerprintResult` is always `null` from v1.3.0: the fingerprint
was withdrawn until it is rebuilt from real app output.
`imageMetadata.jpegQuantTables.estimatedQuality` is the libjpeg-equivalent
quality from the file's own table from v1.3.0 (before, it was about 100
minus the quality), and `knownSource` is always `null`.
`thumbnailCheck` compares the small preview picture a camera stores in the
file with the main image. From v1.3.0 it has `status`: `matches` or
`differs` when the comparison ran, and `notCompared` with a `reason`
(`noPreview`, `fileTypeHasNone`, `previewUnreadable`, `imageUnreadable`,
`aspectMismatch`) when it did not. Before comparing, the two pictures are
put the same way up using the EXIF Orientation, and black bars are cut
from the preview; `aspectMismatch` means their shapes still differ by
more than 3%. `hammingDistance` and `differenceScore` are `null` unless
it ran. Before v1.3.0 the preview of a JPEG was never read, and a result
with `hasThumbnail` true and both measurements `null` was a preview that
was not compared, although its `summary` said it matched.
`inputQuality.jpegQualityEstimate` is a bytes-per-pixel band used for the
JPEG ghost weight, not the file's quality; `inputQuality.jpegTableQuality`
(v1.3.0) is the quality from the file's own table, read with or without EXIF.
Several also have a flat score: `elaScore`, `noiseScore`, `copyMoveScore`,
`deepfakeScore`. Image-producing detectors return their heat maps as base64
inside their objects, which makes responses large.

`aiGenerator` names the generator when the file's Content Credentials declare
one. Video and audio analysis was withdrawn from v1.0, so `videoMetadata`,
`audioMetadata`, `videoDeepfakeResult`, `transcriptionResult` and
`claimVerdict` are normally `null`. **(Unreleased)** `claimCheckResult` and
`aiDescription` are no longer in the result, and `POST /api/v1/claims/check`
is gone (`404`): claim checking and image description depended on Ollama,
which Jura Trace no longer supports.

The full schema of each object is in `src-tauri/src/verify/types.rs` and
`src-tauri/src/sidecar.rs`, and mirrored for TypeScript in
`ui/src/lib/types.ts`. The OpenAPI document does not describe the
verification result in detail.

### `provenance`

Present on every verification result. Use it to record exactly what produced
a result.

```json
"provenance": {
  "engineVersion": "1.1.0",
  "sidecarVersion": "1.1.0",
  "modelHashes": {
    "deepfakeClassifier": "<sha256>",
    "univfdProbe": "<sha256>"
  },
  "verificationMode": "deep",
  "timestampUtc": "2026-10-01T12:00:00Z",
  "trustListFetched": "2026-12-01"
}
```

| Field | Type | Meaning |
|---|---|---|
| `engineVersion` | string | The application version |
| `sidecarVersion` | string or null | `null` when the sidecar was unavailable |
| `modelHashes.deepfakeClassifier` | string or null | SHA-256 of the classifier model; `null` when not loaded |
| `modelHashes.univfdProbe` | string or null | SHA-256 of the CLIP probe model; `null` when not loaded |
| `verificationMode` | string | `quick`, `standard` or `deep` |
| `timestampUtc` | string | RFC 3339 time the verification completed |
| `trustListFetched` | string | **(v1.3.0)** Date (YYYY-MM-DD) the C2PA trust lists compiled into this build were fetched. A signer added to the list after that date shows as untrusted. Empty on results stored by earlier versions |

### Same file, same result

Verifying the same bytes twice in the same mode, on the same installation,
gives the same response apart from `provenance.timestampUtc` and
`methodology.analysedAt`. **(v1.2.0)** A test holds the server to this
(`test_a8_the_same_file_gives_the_same_result`), so an archived result can
be reproduced. A different version, different models (see
`provenance.modelHashes`) or a sidecar that was unavailable for one of the
two runs can give a different result, and the response says which. So can
a build with newer trust lists (see `provenance.trustListFetched`).

### `methodology`

An older block with overlapping content, kept because the PDF and case
exports read it: `pipelineVersion`, `sidecarVersion`, `classifierModelHash`,
`univfdProbeModelHash`, `analysisMode`, `analysedAt`. New integrations should
read `provenance`.

---

## Errors

Every error has a JSON body:

```json
{
  "code": "BadRequest",
  "message": "Missing 'file' field"
}
```

`code` is the machine-readable part and is stable across releases; branch on
it, not on `message`. The type also defines `requestId`, but the server does
not set it, so it is never present. A `429` adds `rateLimitInfo`, and
**(v1.3.0)** a `401` adds `reason` (see [Authentication](#authentication)).

| `code` | Status | Meaning |
|---|---|---|
| `BadRequest` | 400 | Malformed request, too many batch files, unsafe URL, or a validation failure. In v1.1.0 also a missing field and an empty file |
| `FileTooLarge` | 400 | **(v1.3.1)** An image over the pixel limit (179 megapixels, 20,000 pixels on one side) or a PDF over 200 MB. The status is still `400`; a client from before v1.3.1 sees `BadRequest` or an unknown code with that status. The CLI before v1.3.1 exits 1 for it |
| `MissingField` | 400 | **(v1.2.0)** A required multipart field was not sent, or a batch had no files |
| `EmptyFile` | 400 | **(v1.2.0)** The uploaded file had no bytes |
| `InvalidParameter` | 400 | **(v1.2.0)** `mode` is not a known value, or the query and the body give different ones. **(v1.3.0)** The same for `record` |
| `UnsupportedParameter` | 400 | **(v1.2.0)** `mime_type` or `concurrency` was sent; neither is implemented |
| `PayloadTooLarge` | 413 | **(v1.2.0)** The request body is over 200 MB |
| `Unauthorized` | 401 | No usable key. **(v1.3.0)** `reason` says which: `missing_key`, `malformed_key`, `unknown_key` or `revoked_key` |
| `HostNotAllowed` | 403 | **(v1.3.0)** The request was addressed to a name that is not a loopback name. See [Requests from web pages](#requests-from-web-pages-v130) |
| `OriginNotAllowed` | 403 | **(v1.3.0)** The request came from a web page. **(v1.3.1)** Or from a browser extension that is not paired with the key sent, or that asked for a route a paired extension may not use. See [Paired browser extensions](#paired-browser-extensions-v131) |
| `CrossSiteRequest` | 403 | **(v1.3.0)** The browser marked the request as sent from another site |
| `ClientHeaderRequired` | 403 | **(v1.3.0)** A keyless request without `X-Jura-Client`. See [Using the API without a key](#using-the-api-without-a-key-v130) |
| `KeyRequired` | 403 | **(v1.3.0)** A keyless request asked for `record=history` |
| `HistoryNotAllowed` | 403 | **(v1.3.1)** A key paired with a browser extension asked for `record=history`. See [Paired browser extensions](#paired-browser-extensions-v131) |
| `OutOfScope` | 403 | **(v1.3.1)** The key is valid but its scope does not cover this route. See [Key scope](#key-scope-v131) |
| `PairingCodeWrong` | 403 | **(v1.3.1)** The pairing code sent is not the live one. See [Pairing](#pairing-v131) |
| `TooManyAttempts` | 429 | **(v1.3.1)** Five wrong pairing codes in the last minute; wait for `Retry-After`. See [Pairing](#pairing-v131) |
| `TimestampChoiceRequired` | 409 | Signing in Standard network mode before the timestamp choice is made |
| `FileSystem` | 422 | The file could not be read or written |
| `C2pa` | 422 | A Content Credentials operation failed |
| `UnsupportedFormat` | 422 | Fingerprinting a non-image. **(v1.2.0)** Also verifying content of a type the pipeline does not analyse. **(v1.3.0)** Also verifying a document that is not a PDF, and signing a PDF or another format Jura Trace does not sign |
| `FingerprintFailed` | 422 | Fingerprinting could not decode the image |
| `RateLimitExceeded` | 429 | See [Limits](#limits) |
| `Internal` | 500 | An internal failure, including database errors |
| `ServiceUnavailable` | 503 | The analysis service failed, or the feature is not available |

In v1.1.0 `BadRequest` covers several different caller mistakes. From v1.2.0
they have the separate codes above, with the same HTTP statuses as before
except where the table says otherwise. A client written against v1.1.0 that
matches on `BadRequest` for an empty file or a missing field needs the new
codes added.

---

## Limits

| Limit | Value |
|---|---|
| Request body | 200 MB, for single and batch uploads alike. 50 MB for a key paired with a browser extension (v1.3.1) |
| Files per batch | 20 |
| URL download timeout | 30 s |
| Rate limit | Per key, a token bucket of `rateLimit` requests (default 100) refilled every 60 s |

When a request is over the limit the response is `429`:

```json
{
  "code": "RateLimitExceeded",
  "message": "Rate limit of 100 requests per minute exceeded. Retry after 37 seconds.",
  "rateLimitInfo": { "limit": 100, "remaining": 0, "resetSeconds": 37 }
}
```

with `X-RateLimit-Limit`, `X-RateLimit-Remaining`, `X-RateLimit-Reset`
(seconds until reset, not a timestamp) and `Retry-After` headers. Successful
authenticated responses also carry the three `X-RateLimit-*` headers.

**Verifications run one at a time.** The pipeline holds a single lock for
the whole of each verification, shared with the desktop app's own Verify page,
so concurrent requests to the verify routes queue behind each other and
behind anything the user is verifying in the app. Set client timeouts with
that in mind. There is no per-request `mime_type` or `concurrency` parameter.
In v1.1.0 sending them has no effect. **(v1.2.0)** Sending either as a query
parameter on a verify route returns `400 UnsupportedParameter` naming it,
instead of being silently ignored. Other unknown query parameters are
ignored. `concurrency` is refused rather than implemented because it could
not do anything: verifications run one at a time by design, so two never
interleave their detectors, and a batch with more than one worker would only
queue at the same place.

Browser requests are allowed only from the app's own origins
(`localhost:1420`, `localhost:8300` and their `127.0.0.1` forms); other web
pages cannot call the API from a browser.

---

## Schema as a public API contract

From v1.0 the JSON shape of every response in this document is a public API
contract, and the C2PA Validator Conformant award makes the verification
result an evidence-bearing record. Within v1.x:

- New fields may be added at any time. Clients must ignore fields they do not
  know.
- Existing fields are not renamed and their types do not change. A field that
  is a string does not become nullable.
- A field is removed only after at least one minor release in which it is
  still sent (possibly as `null`) with a `CHANGELOG.md` note, and not before
  v2.0.
- `/api/v1/` paths stay for at least one full release after a v2.0.

The contract is the wire format as implemented. Where this document and the
server disagree, the server is right and the document is the bug. Schema
changes are recorded in `CHANGELOG.md` with the prefix `[schema]`.

---

## The `jura` CLI

**(v1.2.0)** `jura` is a thin client of this API. It uploads, waits, prints
the response, and exits with a code from the table below. Every analysis
runs in the server. It ships in every installer beside the app, with
`jura-trace-api`; [CLI_QUICKSTART.md](CLI_QUICKSTART.md) says where, and how
to get a key. The source is `cli/` (`cargo install --path cli` builds it).

```bash
jura verify photo.jpg                       # 0 whenever an analysis was produced
jura verify a.jpg b.png --format json       # one JSON document per file
jura verify "*.jpg" --format ndjson         # one line per file, with its exit code
jura verify ~/case --recursive              # every file Check reads in a folder and below
jura verify --url https://example.org/a.jpg --mode quick
jura verify photo.jpg --fail-on uncertain   # 20 if the band is uncertain or untrusted
jura verify photo.jpg --require-complete    # 8 if the result is degraded
jura verify photo.jpg --wait-ready          # wait up to 300 s for the analysis engine
jura version                                # client, engine and API versions
jura auth setup                             # make a key for this computer and store it
jura auth set-key -                         # store a key in the OS keyring, read from stdin
jura auth show-key                          # which key, from where, masked
jura auth status                            # does the server accept it
jura auth clear-key
jura sign photo.jpg --creator "Ada Lovelace" --made-with capture --license CC-BY-4.0
```

**Where the address and key come from**, first match wins:

```
--api-url <url>  >  JURA_API_URL  >  http://127.0.0.1:8300
--api-key <key>  >  JURA_API_KEY  >  OS keyring  >  none
```

`--api-key` puts the key in shell history and the process list, so prefer
the other two. `JURA_NO_KEYRING=1` skips the keyring, for CI runners and
containers that have none.

**Output.** `--format text`, the default, is for people and may change in
any release. `--format json` prints the API response body (pretty-printed;
with `--compact`, one line per document), so the schema and the
compatibility rules above apply to it unchanged. Errors go to stderr, never
to stdout. The format never depends on whether stdout is a terminal.

**NDJSON.** `--format ndjson` writes one line per input to `verify`:
`{"input": "a.jpg", "exit": 0, "response": {…}}`, where `response` is the
API body exactly as `--format json` would print it, or
`{"input": "b.jpg", "exit": 4, "error": {"message": "…"}}` when no analysis
came back. `exit` is that input's own code from the table below; the process
exits with the rule for several files.

**Signing.** `jura sign <file> --creator <name> --made-with <how>` (how:
`capture`, `digital-creation`, `ai-assisted` or `ai-generated`, with an
optional `--model` for the AI choices) adds Content Credentials
through `POST /api/v1/protect/sign` and writes the signed copy beside the
original as `<name>_signed.<ext>` (or `--output`). It never replaces an
existing file without `--force`. In Standard network mode with nobody asked,
pass `--timestamp` or `--no-timestamp`; otherwise it exits 1 with the
server's `TimestampChoiceRequired`.

**Several files.** They are sent one after another, and every one is tried.
The exit code is that of the first failure if there was one, otherwise 20 if
any verdict met `--fail-on`, otherwise 0. A server that cannot be reached
or refuses the key stops the run, because every later file would fail the
same way.

**Folders and patterns (v1.3.0).** A folder is read one level deep, or all
the way down with `--recursive`. Wildcard patterns (`*`, `?`, and `[abc]`
except on Windows) are expanded by `jura`, so they work in PowerShell and
cmd, which do not expand them. Files found this way are limited to JPEG,
PNG, TIFF, WebP, HEIC, AVIF and PDF, and MP4, MOV and M4A for Content
Credentials only (the app's list); the rest are skipped
and counted, and hidden files are left out. A file named directly is always
sent. Files go in sorted name order, one at a time, and each result is
written as it arrives. A folder with no file Check reads, or a pattern with
no match, is a failure with exit 4 (with its own NDJSON line), and the rule
above applies to the batch. A summary line goes to stderr. A
`RateLimitExceeded` answer to `verify` is waited out (for the seconds its
message names, up to 60, three times) before it counts as exit 6.

**`jura auth setup` (v1.3.0)** runs the `jura-trace-api` beside `jura` (then
the install folders, then `PATH`; `JURA_TRACE_API` names another) as
`keys add --name <this computer>`, reads the key from its standard output,
stores it in the OS keyring and checks it with `GET /api/v1/stats`. The key
is never printed, logged, or passed on a command line. Exit 0 when a key is
stored (also when nothing answers yet to check it), 1 when setup cannot
finish, 3 when the API refuses the key. With no keyring it makes no key
unless `--print-key` is given, which prints the key alone on stdout.

**`--timeout`** is per request, 600 seconds by default; `0` waits
indefinitely. Verifications queue behind each other (see [Limits](#limits)),
so a busy server can need it.

### Exit codes

This is the single authoritative table; it replaces the two inconsistent
tables earlier versions of this document carried. Codes 0 to 6 keep their
published meanings, with the two corrections below. New codes are only ever
added, never reassigned.

| Code | Name | Meaning |
|---|---|---|
| 0 | success | The command completed. For `verify`, an analysis was produced, **whatever the verdict** |
| 1 | usage | Bad arguments, an unknown subcommand, or conflicting flags; or the server refused the request as malformed (`MissingField`, `InvalidParameter`, `UnsupportedParameter`, `BadRequest`) |
| 2 | unreachable | Could not connect to the API; or `--wait-ready` ran out with nothing answering |
| 3 | auth | No key, a malformed key, or a rejected key (`Unauthorized`) |
| 4 | file | A local input problem: missing, unreadable, empty, or over 200 MB (also `EmptyFile`, `PayloadTooLarge`). **(v1.3.1)** Also an image over the pixel limit or a PDF over the size limit (`FileTooLarge`) |
| 5 | format | The server refused the content (`UnsupportedFormat`, `FileSystem`, `C2pa`) |
| 6 | server | The server failed (HTTP 5xx, `RateLimitExceeded`), or answered with something that is not the API's JSON |
| 7 | timeout | The request exceeded `--timeout`; or `--wait-ready` expired with the server answering, or found the engine `failed` or `absent` |
| 8 | incomplete | No usable verdict: `--require-complete` and a degraded response, or `--fail-on` and an `inconclusive` band |
| 20 | verdict | `--fail-on` was given and the verdict met the threshold |

Codes 1 to 8 mean no usable verification was produced; 0 and 20 mean one was.
A low trust score is not a failure: without `--fail-on`, a file that scores
0.02 exits 0 and the caller reads the verdict from the output.

`--fail-on untrusted` exits 20 for `untrusted`; `--fail-on uncertain` for
`uncertain` or `untrusted`. The band is the server's
[`verdict`](#verdict); the client never bands a score itself. An
`inconclusive` band exits **8**, not 20, because there is no verdict to meet a
threshold (decided 3 October 2026). A server from before v1.2.0 sends no
band, so `--fail-on` against it also exits 8.

The two corrections to what was published before:

- **6 is server errors only.** An earlier table also mapped a degraded
  response to 6. A degraded response is a `200` with real results, and a
  caller who needs completeness asks for it with `--require-complete` and gets
  8.
- **5 follows the error `code`, not the HTTP status.** An earlier table tied 5
  to HTTP 422 and another to HTTP 400. The server returns 400 for several
  unrelated problems, so the CLI reads `code` and falls back to the status
  only for codes it does not know.

---

## Examples

All assume a key in `JURA_API_KEY`, including its `jt_` prefix: the same
variable `jura` reads. See [Getting a key](#getting-a-key).

### cURL

```bash
# One file, full detector set
curl -s -H "Authorization: Bearer $JURA_API_KEY" \
  -F "file=@photo.jpg" -F "mode=deep" \
  http://127.0.0.1:8300/api/v1/verify | jq '.data.overallTrust, .degraded'

# A URL, with the mode stated (its default is standard)
curl -s -H "Authorization: Bearer $JURA_API_KEY" -H "Content-Type: application/json" \
  -d '{"url":"https://example.org/photo.jpg","mode":"deep"}' \
  http://127.0.0.1:8300/api/v1/verify/url

# Three files in one request
curl -s -H "Authorization: Bearer $JURA_API_KEY" \
  -F "files=@a.jpg" -F "files=@b.png" -F "files=@c.webp" -F "mode=deep" \
  http://127.0.0.1:8300/api/v1/verify/batch | jq '.data.items[] | {filename, success}'
```

### Python

```python
import os
import requests

API = "http://127.0.0.1:8300/api/v1"
headers = {"Authorization": f"Bearer {os.environ['JURA_API_KEY']}"}

with open("photo.jpg", "rb") as fh:
    r = requests.post(
        f"{API}/verify",
        headers=headers,
        files={"file": fh},
        data={"mode": "deep"},  # a form field, not a query parameter
        timeout=300,
    )

if r.status_code != 200:
    err = r.json()
    raise SystemExit(f"{r.status_code} {err['code']}: {err['message']}")

body = r.json()
result = body["data"]
print(result["overallTrust"], result["mode"], body["degraded"])
print(result["provenance"]["engineVersion"])
```

### JavaScript (Node 18 or later)

```javascript
import { readFile } from 'node:fs/promises';

const form = new FormData();
form.append('file', new Blob([await readFile('photo.jpg')]), 'photo.jpg');
form.append('mode', 'deep');

const res = await fetch('http://127.0.0.1:8300/api/v1/verify', {
  method: 'POST',
  headers: { Authorization: `Bearer ${process.env.JURA_API_KEY}` },
  body: form,
});
const body = await res.json();
if (!res.ok) throw new Error(`${res.status} ${body.code}: ${body.message}`);
console.log(body.data.overallTrust, body.degraded);
```

---

## Related documents

- [`src-tauri/src/api/`](../src-tauri/src/api/): the server; `routes.rs` for the handlers, `error.rs` for error codes
- [`src-tauri/src/verify/types.rs`](../src-tauri/src/verify/types.rs): `VerificationResult`, `Provenance` and `MethodologyRecord`
- [`src-tauri/tests/api_integration.rs`](../src-tauri/tests/api_integration.rs): integration tests against the router
- [`docs/ARCHITECTURE.md`](ARCHITECTURE.md): the wider system
