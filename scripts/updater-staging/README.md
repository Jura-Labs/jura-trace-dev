# The macOS staging leg, as a command

`stage.sh` runs the release gate's staging leg: a pristine, publicly
downloaded Jura Trace v1.0.0 receives the local v1.1.0 build through the
real updater path, on this Mac, without the live endpoint ever being
touched. It is the rehearsal for the live leg, which is done by hand on
pristine installs after the real assets go live.

## Why it works

`tauri-plugin-updater` does not share the application's HTTP stack. It uses
`reqwest` with `rustls-platform-verifier`, so it validates TLS against the
system trust store. A throwaway certificate authority trusted in your login
keychain, a leaf certificate for `juralabs.org`, one line in `/etc/hosts`
sending `juralabs.org` to `127.0.0.1`, and a local HTTPS server on port 443
are therefore enough to make the installed v1.0.0 fetch our manifest instead
of the live one. `.github/workflows/updater-e2e.yml` uses the same trick on
Windows in CI. The Mac leg goes further, because a person can then press
Check for Updates and watch the install and relaunch, which the CI leg
cannot observe.

The public v1.0.0 already carries the current updater public key (rotated
22 May 2026, before v1.0.0 shipped), so a manifest and archive signed with
`~/.tauri/jura-trace-v10.key` verify on it. That is what makes this a real
rehearsal rather than a simulation.

## Run it

Build first, so there is a v1.1.0 archive and signature to serve:

```bash
scripts/build-local-mac.sh
```

Then, in order:

```bash
scripts/updater-staging/stage.sh prepare      # no sudo; downloads v1.0.0 once, ~850 MB
scripts/updater-staging/stage.sh trust        # no sudo; macOS asks for your password once
sudo scripts/updater-staging/stage.sh serve   # hosts entry + port 443; Ctrl-C to stop
```

With `serve` running, in another terminal:

```bash
open "$HOME/Applications/jura-trace-updater-staging/Jura Trace.app"
```

Watch the `serve` log. Within about a minute of launch the startup check
requests `/api/updates/latest.json`; the app reports that 1.1.0 is available
but installs nothing, by design. Then Settings, Check for Updates. The log
shows `/staging/Jura.Trace.app.tar.gz` being fetched, the app verifies the
minisign signature against its built-in key, installs, and relaunches as
1.1.0. Confirm with:

```bash
/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" \
  "$HOME/Applications/jura-trace-updater-staging/Jura Trace.app/Contents/Info.plist"
curl -s http://127.0.0.1:8300/api/v1/health
```

The first should print `1.1.0`; the second should report `sidecarAvailable`
true, which is the compiled launcher doing its job inside an app delivered
by the updater. Record the result in `docs/release/macos-smoke-checklist.md`
section 5.

Finish with Ctrl-C on `serve` (it restores `/etc/hosts` itself) and:

```bash
scripts/updater-staging/stage.sh untrust
scripts/updater-staging/stage.sh status       # everything should read absent / free
```

## New-client mode: a local build as the installed app

The run above installs the public v1.0.0, so it tests the old updater
client. From BL-NET-001 the check and install run in Rust
(`src-tauri/src/update_check.rs`), one endpoint at a time, and each request
is written to the `network_events` table. To test that client, the installed
app must be a local build too. You need two builds of the same code:

- build A, the installed app, at the version in `tauri.conf.json` (say
  1.2.0). Copy its `Jura Trace.app` out of the bundle folder before the next
  build overwrites it.
- build B, the served update, with the version bumped (say 1.2.1) in
  `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`. Do not commit the
  bump. Keep its `Jura Trace.app.tar.gz` and `.sig` together.

Then:

```bash
JURA_STAGE_OLD_APP="/path/to/build-A/Jura Trace.app" \
JURA_STAGE_NEW_ARCHIVE="/path/to/build-B/Jura Trace.app.tar.gz" \
  scripts/updater-staging/stage.sh prepare
```

`JURA_STAGE_NEW_ARCHIVE` defaults to the bundle folder, so it can be left out
when build B was the last build. In this mode `prepare` copies build A to the
throwaway location afresh each time (a previous run leaves the updated bundle
there), reads the served version from the archive's own `Info.plist` rather
than from `tauri.conf.json`, and refuses unless the served version is higher.
It writes the manifest twice: `latest.json`, and the path the new client
actually asks for, `/api/updates/darwin-aarch64-app/<installed version>`.
Without the second, the client gets a 404 from `juralabs.org` and moves on to
the live GitHub endpoint. `trust` and `serve` are unchanged.

Differences when you run it:

- Quit any other Jura Trace first. The staged app shares its data folder,
  database and sidecar port 8300 with an installed copy.
- In Standard mode the new client makes no automatic check, so the first
  request in the `serve` log comes when you press Settings, Check for
  Updates. In Enhanced mode the launch check asks first (and installs
  nothing; its row says `automatic`). Pressing Check for Updates gives:
  `GET /api/updates/darwin-aarch64-app/1.2.0` with 200, then straight away
  `GET /staging/Jura.Trace.app.tar.gz` with 200 (Settings shows "Version
  1.2.1 is available, downloading..."), then the app installs and relaunches.
- The network activity rows land in the app's database:

  ```bash
  sqlite3 "$HOME/Library/Application Support/org.juralabs.trace/jura_trace.db" \
    "SELECT at, purpose, host, started_by, outcome FROM network_events
     WHERE purpose LIKE 'update%' ORDER BY id DESC LIMIT 5;"
  ```

  Expect an `update_check` row and an `update_download` row, both for host
  `juralabs.org` with outcome `ok`. An `update_check` row for `juralabs.org`
  marked `failed` followed by one for `github.com` means the staged endpoint
  did not answer and the client asked the live one instead; the app then
  usually just says it is up to date. (A `db_path` in that folder's
  `config.json` or `JURA_DB_PATH` moves the database.)

## What it does not touch

Nothing is written to `/Applications`. The throwaway v1.0.0 lives in
`~/Applications/jura-trace-updater-staging/` on the boot volume, and the
updater replaces that copy in place. It has to be on the boot volume: the
updater moves the running bundle aside with a rename into a temp directory
there, and a bundle on another volume fails with "Cross-device link (os
error 18)". That is exactly what the first real run hit on 9 September 2026
with the throwaway on the SSD; the DMG still lives under the stage root.
The only things changed outside the stage root are that folder, the hosts
entry and the keychain trust, the last two undone by the commands above and
all visible in `status`. Confirm the hosts entry is gone before any real update check, or
you will be testing against yourself indefinitely.

## Overrides, for testing the helper itself

`STAGE_PORT` (default 443), `HOSTS_FILE` (default `/etc/hosts`) and
`STAGE_ROOT` (default `$CARGO_TARGET_DIR/updater-staging`, remembered by
`prepare` in a gitignored marker so `sudo`, which drops the variable, still
finds it) and `JURA_STAGE_APP_DIR` (default
`~/Applications/jura-trace-updater-staging`). `JURA_STAGE_OLD_APP` and
`JURA_STAGE_NEW_ARCHIVE` are described under new-client mode. The CA and leaf
are valid for one day; `prepare` makes a new pair when the old one is about
to expire, and refuses while the old CA is still trusted. Running
`STAGE_PORT=8443 HOSTS_FILE=/tmp/hosts.copy stage.sh serve` exercises
everything except the two privileged steps, and is how the helper was
checked before its first real run on 9 September 2026.

## What this proves, and what it does not

Proves: the shipped v1.0.0 binary resolves the endpoint, trusts the TLS,
accepts the manifest, verifies the signature, downloads, installs and
relaunches, and the installed 1.1.0 starts its sidecar. That is release gate
item 1 in full.

Does not prove: anything about production DNS, the Cloudflare worker, or the
GitHub fallback, all of which are bypassed by design. Those are the live
leg's job. And it is macOS only; Windows is covered by `updater-e2e.yml` for
the request path and by hand in the UTM VM for acceptance, and Linux cannot
be tested until two AppImage-bearing releases exist.
