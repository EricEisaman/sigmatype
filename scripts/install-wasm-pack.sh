#!/usr/bin/env bash
set -euo pipefail
VERSION="0.15.2"
if command -v wasm-pack >/dev/null 2>&1 && test "$(wasm-pack --version)" = "wasm-pack $VERSION"; then
  echo "wasm-pack $VERSION already installed"
  exit 0
fi
ARCHIVE="wasm-pack-v$VERSION-x86_64-unknown-linux-musl"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -sSfL "https://github.com/rustwasm/wasm-pack/releases/download/v$VERSION/$ARCHIVE.tar.gz" -o "$TMP/wasm-pack.tar.gz"
tar xzf "$TMP/wasm-pack.tar.gz" -C "$TMP"
mkdir -p "$HOME/.cargo/bin"
install -m755 "$TMP/$ARCHIVE/wasm-pack" "$HOME/.cargo/bin/wasm-pack"
"$HOME/.cargo/bin/wasm-pack" --version
