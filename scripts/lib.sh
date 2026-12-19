#!/usr/bin/env bash
set -eu
ROOT="$(cd "$(dirname "${BASH_SOURCE:-$0}")/.." && pwd)"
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
  if test ! -d web/node_modules || test ! -d web/node_modules/playwright-core; then
    (cd web && npm ci)
  fi
}

ensure_browser() {
  if test -r /proc/meminfo; then
    available_kb="$(awk '/MemAvailable/ { print $2 }' /proc/meminfo)"
    echo "e2e browser memory available: ${available_kb} kB"
    if test "$available_kb" -lt 1048576; then
      echo "e2e browser needs at least 1048576 kB available memory" >&2
      exit 1
    fi
  fi
  (cd web && ./node_modules/.bin/playwright-core install --no-progress chromium-headless-shell)
  set -- "$HOME"/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell
  if test -f "$1" && ldd "$1" 2>/dev/null | grep -q "not found"; then
    echo "e2e browser system libraries missing; installing Playwright system deps"
    (cd web && ./node_modules/.bin/playwright-core install --with-deps --no-progress chromium-headless-shell)
  fi
}
