#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
bash scripts/build-wasm.sh
node scripts/e2e-wasm.mjs
ensure_web_deps
(cd web && npm run build)
ensure_browser

PREVIEW_LOG="/tmp/sigmatype-preview.log"
PREVIEW_INDEX="/tmp/sigmatype-index.html"
(cd web && exec ./node_modules/.bin/vite preview --host 127.0.0.1 --port 4173 --strictPort) > "$PREVIEW_LOG" 2>&1 &
PREVIEW_PID=$!
trap 'kill "$PREVIEW_PID" 2>/dev/null || true' EXIT INT TERM

attempts=0
until curl -fsS http://127.0.0.1:4173/ > "$PREVIEW_INDEX" 2>/dev/null; do
  attempts=$((attempts + 1))
  if test "$attempts" -ge 50; then
    cat "$PREVIEW_LOG"
    exit 1
  fi
  sleep 0.2
done

grep -q "SigmaType" "$PREVIEW_INDEX"
grep -q "wasm-status" "$PREVIEW_INDEX"
curl -fsS http://127.0.0.1:4173/favicon.svg > /dev/null
set -- web/dist/assets/*.wasm
test -f "$1"
test -s "$1"
echo "e2e preview ok: index, favicon, and $1 served on port 4173"
node scripts/e2e-browser.mjs
node scripts/mcp-smoke.mjs

kill "$PREVIEW_PID" 2>/dev/null || true
wait "$PREVIEW_PID" 2>/dev/null || true
trap - EXIT INT TERM
echo "e2e ok"
