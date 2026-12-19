#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
bash scripts/build-wasm.sh
ensure_web_deps

SMOKE_LOG="/tmp/sigmatype-smoke.log"
SMOKE_INDEX="/tmp/sigmatype-smoke-index.html"
(cd web && exec ./node_modules/.bin/vite --host 127.0.0.1 --port 5174 --strictPort --bypass-lock) > "$SMOKE_LOG" 2>&1 &
SMOKE_PID=$!
trap 'kill "$SMOKE_PID" 2>/dev/null || true' EXIT INT TERM

attempts=0
until curl -fsS http://127.0.0.1:5174/ > "$SMOKE_INDEX" 2>/dev/null; do
  attempts=$((attempts + 1))
  if test "$attempts" -ge 50; then
    cat "$SMOKE_LOG"
    exit 1
  fi
  sleep 0.2
done

grep -q "SigmaType" "$SMOKE_INDEX"
grep -q "wasm-status" "$SMOKE_INDEX"
grep -q "/src/main.ts" "$SMOKE_INDEX"
curl -fsS http://127.0.0.1:5174/favicon.svg > /dev/null
curl -fsS http://127.0.0.1:5174/src/main.ts > /dev/null
curl -fsS http://127.0.0.1:5174/src/wasm-pkg/sigma_wasm.js > /dev/null
curl -fsS http://127.0.0.1:5174/src/wasm-pkg/sigma_wasm_bg.wasm > /dev/null
echo "smoke ok: dev server index, entry module, favicon, and WASM assets served on port 5174"

kill "$SMOKE_PID" 2>/dev/null || true
wait "$SMOKE_PID" 2>/dev/null || true
trap - EXIT INT TERM
