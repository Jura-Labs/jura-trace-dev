---
title: "Jura Trace from the command line"
description: "Run Jura Trace's analysis from a terminal or a script: the jura client and the jura-trace-api server, where the installers put them, getting a key, and checking a file."
last-updated: 10 December 2026
status: v1.3.0
---

# Jura Trace from the command line

From v1.2.0 every Jura Trace installer includes two command-line programs
beside the app:

- **`jura`**, the client. It sends a file to Jura Trace, waits for the
  analysis, prints the result, and exits with a code a script can act on.
- **`jura-trace-api`**, the analysis server without the app's window, for
  machines nobody sits at.

Everything is analysed on your own machine, as in the app. `jura` talks to
Jura Trace at `http://127.0.0.1:8300`, which is either the app (while it is
open) or `jura-trace-api`. Only one of the two can use that address at a
time.

A result is evidence for a person to weigh: a trust score, the band the app
shows, and what each detector found. It is not a finding that a file is
genuine or fake.

## 1. Find the programs

| | `jura` | `jura-trace-api` |
|---|---|---|
| macOS | `/Applications/Jura Trace.app/Contents/MacOS/jura` | `/Applications/Jura Trace.app/Contents/MacOS/jura-trace-api` |
| Windows, setup.exe | `%LOCALAPPDATA%\Jura Trace\jura.exe` | `%LOCALAPPDATA%\Jura Trace\jura-trace-api.exe` |
| Windows, .msi | the same folder, or `%ProgramFiles%\Jura Trace\` | beside `jura.exe` |
| Linux, .deb | `/usr/bin/jura` | `/usr/bin/jura-trace-api` |
| Linux server tarball | `jura` in the folder you unpack | `jura-trace-api` beside it |

On Linux the .deb puts both on your `PATH`. The AppImage carries them inside
the image, where they are not easily run; use the .deb for command-line work.

**A Linux server with no desktop** can use the server tarball from the
release page, `JuraTrace-<version>-Linux-x86_64-server.tar.gz`. It holds
`jura-trace-api`, `jura`, the analysis engine and its models, needs no
desktop libraries (only glibc 2.35 or later), and has a `README.txt`.

On macOS and Windows the install folder is not on your `PATH`, so `jura` on
its own gives "command not found". Either type the full path:

```bash
"/Applications/Jura Trace.app/Contents/MacOS/jura" --version
```

```powershell
$jura = "$env:LOCALAPPDATA\Jura Trace\jura.exe"
if (-not (Test-Path $jura)) { $jura = "$env:ProgramFiles\Jura Trace\jura.exe" }
& $jura --version
```

or add the folder to your `PATH` once, as below. The rest of this page
writes `jura` and `jura-trace-api` as if they were on it.

**macOS**, to type `jura` rather than the full path, link both into a
directory on your `PATH`:

```bash
sudo mkdir -p /usr/local/bin
sudo ln -sf "/Applications/Jura Trace.app/Contents/MacOS/jura" /usr/local/bin/jura
sudo ln -sf "/Applications/Jura Trace.app/Contents/MacOS/jura-trace-api" /usr/local/bin/jura-trace-api
```

**Windows**, in PowerShell, after the two `$jura` lines above, to add the
install folder to your own `PATH`. Open a new terminal afterwards.

```powershell
$dir = Split-Path $jura
$user = [Environment]::GetEnvironmentVariable("Path", "User")
[Environment]::SetEnvironmentVariable("Path", "$user;$dir", "User")
```

Check:

```bash
jura --version
```

## 2. Create an API key

Every request needs a key. Keys live in the database the app uses, so a key
works with the app and with `jura-trace-api` alike.

**In one step, on any system:**

```bash
jura auth setup
```

This runs the `jura-trace-api` installed beside `jura` to make a key named
after this computer (the name Settings, API keys shows), stores it in your
operating system's keyring where `jura` finds it, and checks that Jura Trace
accepts it. The key never appears on screen, on the clipboard or in your
shell history. It is safe to run while the app is open. If the app is not
open, the key is still stored, and `jura auth status` checks it later.

`--name <label>` chooses the name. If a key is already stored, setup says so
and changes nothing; `--force` makes a new one and replaces it (revoke the
old one in Settings, API keys, if nothing else uses it). For a
`jura-trace-api` started with `--db`, pass the same `--db` to setup.

**From the app.** Make the key in the app (Settings, API keys), or with
`jura-trace-api keys add --name my-laptop`, which prints it once. Then store
it. `set-key -` asks for the key; paste it and press Enter.
Reading it this way keeps it out of your shell history:

```bash
jura auth set-key -
jura auth status
```

In CI, or anywhere without a keyring (a Linux server with no desktop, for
example), put the key in `JURA_API_KEY` instead. `jura auth setup` says when
there is no keyring, and makes no key unless you add `--print-key`, which
prints the key alone on standard output so a script can capture it:

```bash
export JURA_API_KEY="$(jura auth setup --print-key)"
```

```powershell
$env:JURA_API_KEY = (& $jura auth setup --print-key)
```

`jura-trace-api keys add --name ci` does the same without the check.

`jura` reads `JURA_API_KEY` before it looks for a keyring.
`JURA_NO_KEYRING=1` stops it looking at all, which a test that must not read
your stored key may want.

**A lost key** cannot be shown again. If you stored it with `jura auth
set-key`, `jura auth show-key --reveal` prints it. Otherwise make a new one,
give it to whatever used the old one, and revoke the old one in Settings,
API keys.

## 3. Start Jura Trace

Either open the app, or run the server on its own:

```bash
jura-trace-api
```

The analysis engine takes a few seconds to start (longer the first time
after installing). `jura verify --wait-ready` waits for it.

## 4. Check a file

```bash
jura verify photo.jpg --wait-ready
```

```
photo.jpg
  verdict      uncertain (0.55)
  mode         deep
  detectors    10 run
  sha256       9f2c1e...
  engine       1.2.0   sidecar 1.2.0   deep   2026-11-02T09:15:44Z
  note         capped: the AI-image detector was inconclusive
```

That text is for people, and can change in any release. A script reads JSON,
which is the API's response, field for field:

```bash
jura verify photo.jpg --format json > photo.result.json
```

The fields are described in [API_WRAPPER.md](API_WRAPPER.md#the-verification-result).
Keep `provenance` with the result: it records the engine version and model
hashes that produced it.

## 5. In a script

`jura verify` exits 0 whenever an analysis was produced, including a
low-trust one. To act on the verdict:

```bash
jura verify "$f" --format json --fail-on uncertain > "$f.json"
case $? in
  0)  echo "trusted" ;;
  20) echo "uncertain or untrusted: review $f" ;;
  8)  echo "no usable verdict for $f (inconclusive, or the engine was not ready)" ;;
  2)  echo "Jura Trace is not running" ;;
  *)  echo "jura failed on $f" ;;
esac
```

Every exit code is in [API_WRAPPER.md](API_WRAPPER.md#exit-codes), with
`--require-complete` (exit 8 when some analysis services were unavailable)
and the rest of the options. `jura --help` and `jura verify --help` list them
too.

## Several files, folders and patterns

`jura verify` takes files, folders and wildcard patterns, and checks the
files one at a time:

```bash
jura verify ~/Pictures/case --format ndjson > results.ndjson
jura verify ~/Pictures/case --recursive
jura verify "*.jpg" "*.png"
```

- **A folder** is read one level deep. Add `--recursive` (`-r`) to read its
  subfolders too.
- **A pattern** (`*`, `?`, and `[abc]` except on Windows) is expanded by
  `jura` itself, so `*.jpg` works the same in PowerShell, cmd, bash and zsh,
  quoted or not. On Windows the match ignores case.
- **Files found in a folder or by a pattern** are limited to the types Check
  reads: JPEG, PNG, TIFF, WebP, HEIC, AVIF and PDF, and MP4, MOV and M4A for
  Content Credentials only. Others are skipped and
  counted, and hidden files (names starting with a dot) are left out. A file
  you name directly is always sent.
- Files are taken in sorted name order. A folder link that loops back is
  read once.
- After a folder or pattern, one summary line goes to standard error: how
  many files were sent, done and failed, how many were skipped, and how many
  subfolders were not opened.

With `--format ndjson` each file gets one line naming the file, its own exit
code, and either the full result or the error. Results are written as each
file finishes, so a large folder needs no more memory than a single file.

**The exit code for a batch** is the code of the earliest file that failed (1
to 8), otherwise 20 if any file met `--fail-on`, otherwise 0. Every file is
tried, except that a server that cannot be reached (2) or that refuses the
key (3) stops the run, because every later file would fail the same way. A
folder with no file Check reads, or a pattern that matches none, counts as a
failure with exit 4, and the other arguments are still checked. If the
server's rate limit is reached, `jura` waits as the server asks and tries
again.

In PowerShell the exit code of the last command is `$LASTEXITCODE`, not
`$?`, and `Out-File -Encoding utf8` keeps the results readable by JSON tools,
which Windows PowerShell's `>` does not:

```powershell
& $jura verify "$HOME\Pictures\case" --recursive --format ndjson |
  Out-File results.ndjson -Encoding utf8
$LASTEXITCODE
```

## Signing

```bash
jura sign photo.jpg --creator "Ada Lovelace" --made-with capture --license CC-BY-4.0
```

adds Content Credentials naming you as the creator and writes
`photo_signed.jpg` beside the original, which is left unchanged.
`--made-with` is required and says how the file was made: `capture` (a
camera or scanner), `digital-creation` (people using software, without AI),
`ai-assisted` or `ai-generated`. For the two AI choices, `--model "Adobe
Firefly"` names the tool. If Jura
Trace is in Standard network mode and nobody has chosen whether signatures
carry a trusted timestamp (which means a request to a timestamp server), add
`--timestamp` or `--no-timestamp`.

## A session that leaves nothing behind

```bash
jura-trace-api --ephemeral
```

starts a server with a new, empty database in the temporary directory and
prints a key for that session. When you stop it with Ctrl+C, the database and
everything the session wrote are deleted. It also uses Standard network mode,
so it makes no network request you did not ask for. A process that is killed
rather than stopped leaves its folder behind; the server prints where it is
when it starts.

## Running `jura-trace-api` as a service

It stays in the foreground and stops cleanly on Ctrl+C or SIGTERM, taking its
analysis engine with it. To run it at boot, use your system's own service
manager (launchd, systemd, or the Windows Task Scheduler) with the full path
from step 1. It listens on `127.0.0.1` only. `jura-trace-api --help` lists
its options, including `--port` and `--db`.
