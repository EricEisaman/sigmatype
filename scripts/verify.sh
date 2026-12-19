#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
bash scripts/build-wasm.sh
ensure_web_deps
(cd web && npm run build)
git status --short
