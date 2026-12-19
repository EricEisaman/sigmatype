#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
ensure_wasm
ensure_web_deps
echo "SigmaType dev server: forward port 5173 in the Ports tab"
cd web
exec npm run dev
