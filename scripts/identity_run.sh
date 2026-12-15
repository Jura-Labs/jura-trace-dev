#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# identity_run.sh: one resumable app-level run for the v1.3.1 identity check.
#
#   SIDECAR_PY=/path/to/venv/bin/python MODELS_DIR=/path/to/models \
#     scripts/identity_run.sh --list FILES.txt --label T --api-bin DIR \
#       [--mode deep|standard] [--out DIR] [--port N] [--sidecar-dir DIR]
#
# Starts jura-trace-api --ephemeral on a private port, runs
# `jura verify --format ndjson` once per path in the list, and appends one
# line per file to OUT/results.ndjson. A file already in results.ndjson is
# skipped, so the script is safe to run again after a power cut: a half
# written last line is dropped first and that file is done again.
# Writes OUT/FREEZE.txt (commit, lock file hashes, model SHA-256s, PyWavelets
# version, list SHA-256) so two runs can be shown to have used the same inputs.
# Compare two runs with scripts/identity_check.py.
#
#   --list FILE        one file path per line (blank lines and # lines skipped)
#   --label NAME       names the run; the default OUT is ./identity-out/NAME-MODE
#   --api-bin DIR      folder holding jura-trace-api and jura
#   --mode MODE        deep (default), standard or quick
#   --out DIR          output folder (kept between runs; that is how it resumes)
#   --port N           default 8341. 8300 and 8317 are refused (the real app
#                      and the golden-set recipe)
#   --sidecar-dir DIR  folder holding the sidecar's main.py (default: this
#                      script's own tree, sidecar/)
#
# SIDECAR_PY and MODELS_DIR have no default on purpose: a run against the
# wrong venv or the wrong models proves nothing, so the script refuses to
# start without both.
set -u

LIST=""; LABEL=""; BIN=""; MODE="deep"; OUT=""; PORT=8341; SIDECAR_DIR=""
usage() { sed -n '3,30p' "$0" | sed 's/^# \{0,1\}//'; }
while [ $# -gt 0 ]; do
  case "$1" in
    --list) LIST=${2:-}; shift 2;;
    --label) LABEL=${2:-}; shift 2;;
    --api-bin) BIN=${2:-}; shift 2;;
    --mode) MODE=${2:-}; shift 2;;
    --out) OUT=${2:-}; shift 2;;
    --port) PORT=${2:-}; shift 2;;
    --sidecar-dir) SIDECAR_DIR=${2:-}; shift 2;;
    -h|--help) usage; exit 0;;
    *) echo "unknown argument: $1" >&2; usage >&2; exit 2;;
  esac
done

die() { echo "identity_run: $*" >&2; exit "${2:-2}"; }

[ -n "${SIDECAR_PY:-}" ] || die "SIDECAR_PY is not set (path to the venv python for this build's sidecar)"
[ -n "${MODELS_DIR:-}" ] || die "MODELS_DIR is not set (the model folder for this build)"
[ -x "$SIDECAR_PY" ] || die "SIDECAR_PY is not executable: $SIDECAR_PY"
[ -d "$MODELS_DIR" ] || die "MODELS_DIR is not a folder: $MODELS_DIR"
[ -n "$LIST" ] && [ -f "$LIST" ] || die "--list FILE is required and must exist"
[ -n "$LABEL" ] || die "--label NAME is required"
[ -n "$BIN" ] || die "--api-bin DIR is required"
[ -x "$BIN/jura-trace-api" ] && [ -x "$BIN/jura" ] || die "$BIN must hold executable jura-trace-api and jura"
case "$MODE" in deep|standard|quick) ;; *) die "--mode must be deep, standard or quick";; esac
case "$PORT" in 8300|8317) die "refused port $PORT";; esac
case "$PORT" in ''|*[!0-9]*) die "--port must be a number";; esac

TREE="$(cd "$(dirname "$0")/.." && pwd)"
[ -n "$SIDECAR_DIR" ] || SIDECAR_DIR="$TREE/sidecar"
[ -f "$SIDECAR_DIR/main.py" ] || die "no main.py in $SIDECAR_DIR"
[ -n "$OUT" ] || OUT="$PWD/identity-out/$LABEL-$MODE"
mkdir -p "$OUT" || die "cannot create $OUT"
RESULTS="$OUT/results.ndjson"
touch "$RESULTS"

sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
LIST_SHA=$(sha256 "$LIST")

# ---- FREEZE.txt: written once, then checked, so a resume cannot quietly mix
# two builds into one results file.
write_freeze() {
  {
    echo "label: $LABEL"
    echo "mode: $MODE"
    echo "tree: $TREE"
    echo "commit: $(git -C "$TREE" rev-parse HEAD 2>/dev/null || echo unknown)"
    if [ -n "$(git -C "$TREE" status --porcelain --untracked-files=no 2>/dev/null)" ]; then
      echo "tree-state: DIRTY (tracked files differ from the commit)"
    else
      echo "tree-state: clean"
    fi
    echo "list: $LIST"
    echo "list-sha256: $LIST_SHA"
    echo "list-lines: $(grep -vc -e '^[[:space:]]*$' -e '^#' "$LIST")"
    echo "pywavelets: $("$SIDECAR_PY" -c 'import pywt;print(pywt.__version__)' 2>&1 | tail -1)"
    echo "python: $("$SIDECAR_PY" -c 'import sys;print(sys.version.split()[0])' 2>&1 | tail -1)"
    echo "jura-trace-api-sha256: $(sha256 "$BIN/jura-trace-api")"
    echo "jura-sha256: $(sha256 "$BIN/jura")"
    echo "-- lock files"
    for f in sidecar/requirements.lock sidecar/requirements-ci.txt src-tauri/Cargo.lock; do
      [ -f "$TREE/$f" ] && echo "$(sha256 "$TREE/$f")  $f"
    done
    echo "-- models (SHA-256 of every file under MODELS_DIR)"
    ( cd "$MODELS_DIR" && find . -type f ! -name '.DS_Store' | LC_ALL=C sort | while IFS= read -r m; do
        echo "$(sha256 "$m")  ${m#./}"
      done )
  } > "$OUT/FREEZE.txt.new"
}
write_freeze
if [ -f "$OUT/FREEZE.txt" ]; then
  # Compare everything except the tree path and the list path, which may
  # legitimately differ between sessions. Commit, tree state, lock files,
  # model hashes, binaries and the list hash must all match.
  strip() { grep -v -e '^tree:' -e '^list:' "$1"; }
  if ! diff <(strip "$OUT/FREEZE.txt") <(strip "$OUT/FREEZE.txt.new") > "$OUT/freeze-diff.txt"; then
    die "FREEZE.txt differs from the one this run started with (see $OUT/freeze-diff.txt). Use a new --out, or delete the old results on purpose." 3
  fi
  rm -f "$OUT/FREEZE.txt.new" "$OUT/freeze-diff.txt"
else
  mv "$OUT/FREEZE.txt.new" "$OUT/FREEZE.txt"
fi

# ---- Drop a half written last line (power cut), so the file is redone.
python3 -I - "$RESULTS" <<'PY'
import sys
p = sys.argv[1]
data = open(p, "rb").read()
if data and not data.endswith(b"\n"):
    data = data[: data.rfind(b"\n") + 1]
    print("identity_run: dropped a partial last line from results.ndjson")
# Failure rows (no response) are not done: drop them so the file is retried.
import json
keep, dropped = [], 0
for line in data.splitlines(keepends=True):
    try:
        ok = isinstance(json.loads(line).get("response"), dict)
    except ValueError:
        ok = False
    if ok:
        keep.append(line)
    else:
        dropped += 1
if dropped:
    print(f"identity_run: dropped {dropped} failure row(s) from results.ndjson; they will be retried")
open(p, "wb").write(b"".join(keep))
PY

# ---- Sidecar wrapper and server.
WRAP="$OUT/sidecar-wrapper.sh"
cat > "$WRAP" <<WRAP
#!/bin/sh
cd "$SIDECAR_DIR" && exec "$SIDECAR_PY" main.py "\$@"
WRAP
chmod +x "$WRAP"

SP=""; KEY=""
stop_server() {
  [ -n "$SP" ] || return 0
  # INT first: the API deletes its ephemeral data on a clean stop. A
  # background job can have INT ignored, so fall back to TERM, then KILL.
  local sig i
  for sig in INT TERM KILL; do
    kill -"$sig" "$SP" 2>/dev/null || break
    for i in $(seq 1 "${IDENTITY_STOP_WAIT:-10}"); do
      kill -0 "$SP" 2>/dev/null || break 2
      sleep 1
    done
  done
  wait "$SP" 2>/dev/null
  SP=""
}
trap 'stop_server' EXIT
trap 'stop_server; exit 130' INT
trap 'stop_server; exit 143' TERM

start_server() {
  touch "$OUT/server.log"
  local mark=$(( $(wc -l < "$OUT/server.log") + 1 ))
  "$BIN/jura-trace-api" --ephemeral --port "$PORT" --sidecar-binary "$WRAP" \
    --models-dir "$MODELS_DIR" --wait-ready >> "$OUT/server.log" 2>&1 &
  SP=$!
  KEY=""
  local i
  for i in $(seq 1 900); do
    KEY=$(tail -n +"$mark" "$OUT/server.log" | grep -o 'jt_[A-Za-z0-9_-]*' | head -1)
    if [ -n "$KEY" ] && tail -n +"$mark" "$OUT/server.log" | grep -qi "ready"; then return 0; fi
    kill -0 "$SP" 2>/dev/null || { SP=""; return 1; }
    sleep 1
  done
  return 1
}

# A result is usable when it is one JSON object with a response and a
# deepfake score. A sidecar that died mid run returns a degraded result with
# no score; that is retried after a restart, never recorded as an answer.
usable() {
  python3 -I -c '
import json, sys
try:
    r = json.loads(sys.stdin.read())
except Exception:
    sys.exit(1)
d = (r.get("response") or {}).get("data") or {}
sys.exit(0 if (d.get("deepfakeResult") or {}).get("score") is not None else 1)
'
}

already_done() {
  python3 -I - "$RESULTS" "$1" <<'PY'
import json, sys
path, want = sys.argv[1], sys.argv[2]
with open(path) as f:
    for line in f:
        try:
            r = json.loads(line)
            if r.get("input") == want and isinstance(r.get("response"), dict):
                sys.exit(0)
        except ValueError:
            pass
sys.exit(1)
PY
}

run_one() {
  "$BIN/jura" verify --api-url "http://127.0.0.1:$PORT" --api-key "$KEY" \
    --mode "$MODE" --format ndjson "$1" 2>>"$OUT/errors.log" | head -n 1
}

start_server || die "the server did not start (see $OUT/server.log)" 2
echo "$(date +%H:%M:%S) server up on $PORT, label $LABEL, mode $MODE"

total=0; done_now=0; skipped=0; failed=0; restarts=0
while IFS= read -r f || [ -n "$f" ]; do
  case "$f" in ''|'#'*) continue;; esac
  total=$((total + 1))
  if already_done "$f"; then skipped=$((skipped + 1)); continue; fi
  line=""
  for try in 1 2 3; do
    line=$(run_one "$f")
    if [ -n "$line" ] && printf '%s' "$line" | usable; then break; fi
    # Restart once per bad file, then try again. Never record a degraded line.
    restarts=$((restarts + 1))
    echo "$(date +%H:%M:%S) no usable result for $f (try $try); restarting the server" | tee -a "$OUT/restarts.log"
    stop_server
    sleep 2
    start_server || die "the server would not restart (see $OUT/server.log)" 4
    line=""
  done
  if [ -z "$line" ]; then
    # Record the failure as a row so the comparator counts it, then go on.
    failed=$((failed + 1))
    python3 -I -c 'import json,sys;print(json.dumps({"input":sys.argv[1],"exit":None,"error":{"message":"identity_run: no usable result after 3 tries"}}))' "$f" >> "$RESULTS"
    continue
  fi
  printf '%s\n' "$line" >> "$RESULTS"
  done_now=$((done_now + 1))
done < "$LIST"

echo "$(date +%H:%M:%S) finished: $total listed, $done_now run now, $skipped already done, $failed failed, $restarts restarts"
[ "$failed" -eq 0 ] || exit 5
exit 0
