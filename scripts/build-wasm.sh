#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
wasm-pack build crates/sigma-wasm --target web --out-dir "$PWD/web/src/wasm-pkg" --out-name sigma_wasm
