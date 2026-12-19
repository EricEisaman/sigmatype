#!/usr/bin/env bash
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
if test -f "$HOME/.cargo/env"; then
  . "$HOME/.cargo/env"
fi

ensure_wasm() {
  if test ! -f web/src/wasm-pkg/sigma_wasm.js; then
    bash scripts/build-wasm.sh
  fi
}

ensure_web_deps() {
  if test ! -d web/node_modules; then
    (cd web && npm ci)
  fi
}
