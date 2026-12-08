#!/bin/bash
# run_app.sh EXP_DIR PORT LIST NAME
# One app-level run of the frozen build: jura-trace-api --ephemeral on PORT
# (never 8300 or 8317), sidecar from this worktree with the component export
# on, then `jura verify --mode deep --format ndjson` for each path in LIST.
# Resumable: paths already in results.ndjson are skipped. A result scored
# without the sidecar (deepfakeScore null) is dropped and the server is
# restarted once; a second sidecar death stops the run (exit 4). On a
# restart the row scored just before the death is dropped and rescored,
# since its deep group may have failed. Verify errors are retried once.
set -u
E=$1; PORT=$2; LIST=$3; NAME=$4
case "$PORT" in 8300|8317) echo "refused port $PORT"; exit 1;; esac
WT="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT="$E/out-$NAME"; mkdir -p "$OUT"
cat > "$OUT/sidecar-wrapper.sh" <<WRAP
#!/bin/sh
export JURA_COMPONENT_EXPORT="$OUT/components.jsonl"
cd "$WT/sidecar" && exec "${SIDECAR_PY:-/Volumes/MAC SSD/dev/cargo-target/sidecar-venv/bin/python}" main.py "\$@"
WRAP
chmod +x "$OUT/sidecar-wrapper.sh"
touch "$OUT/results.ndjson"

start_server() {
  touch "$OUT/server.log"
  MARK=$(( $(wc -l < "$OUT/server.log") + 1 ))
  "$E/bin/jura-trace-api" --ephemeral --port "$PORT" --sidecar-binary "$OUT/sidecar-wrapper.sh" \
    --models-dir "${MODELS_DIR:?set MODELS_DIR}" --wait-ready >> "$OUT/server.log" 2>&1 &
  SP=$!
  KEY=""
  for i in $(seq 1 900); do
    KEY=$(tail -n +"$MARK" "$OUT/server.log" | grep -o 'jt_[A-Za-z0-9_-]*' | head -1)
    tail -n +"$MARK" "$OUT/server.log" | grep -qi "ready" && [ -n "$KEY" ] && return 0
    kill -0 $SP 2>/dev/null || return 1
    sleep 1
  done
  return 1
}

for attempt in 1 2; do
  sleep 2
  start_server || { echo "server did not start"; exit 2; }
  echo "$(date +%H:%M:%S) server up (attempt $attempt)"
  restart=0
  while IFS= read -r f; do
    [ -z "$f" ] && continue
    grep -qF "\"input\":\"$f\"" "$OUT/results.ndjson" && continue
    for try in 1 2; do
      line=$("$E/bin/jura" verify --api-url "http://127.0.0.1:$PORT" --api-key "$KEY" --mode deep --format ndjson "$f" 2>>"$OUT/errors.log")
      [ -n "$line" ] && break
      sleep 15
    done
    [ -z "$line" ] && continue
    if printf '%s' "$line" | grep -q '"deepfakeScore":null'; then
      echo "$(date +%H:%M:%S) sidecar down at $f; restarting" | tee -a "$OUT/restarts.log"
      sed -i '' '$d' "$OUT/results.ndjson"
      restart=1; break
    fi
    printf '%s\n' "$line" >> "$OUT/results.ndjson"
  done < "$LIST"
  kill -INT $SP 2>/dev/null; wait $SP 2>/dev/null
  [ $restart -eq 0 ] && { echo "done $(wc -l < "$OUT/results.ndjson")"; exit 0; }
done
echo "sidecar died twice; stopped"; exit 4
