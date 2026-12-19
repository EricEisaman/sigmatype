#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
LIVE_INDEX="/tmp/sigmatype-live.html"
curl -fsS https://ericeisaman.github.io/sigmatype/ > "$LIVE_INDEX"
grep -q "SigmaType" "$LIVE_INDEX"
grep -q "wasm-status" "$LIVE_INDEX"
echo "live ok: https://ericeisaman.github.io/sigmatype/"
