#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
bash scripts/build-wasm.sh
ensure_web_deps
(cd web && npm run build)
echo "SigmaType production preview: forward port 4173 in the Ports tab"
cd web
exec npm run preview
