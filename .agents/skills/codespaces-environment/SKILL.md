---
name: codespaces-environment
description: Keep Codespaces tooling reproducible. Use when rustc, cargo, wasm-pack, node, or npm is missing, a forwarded port does not open, devcontainer config changes, the container rebuilds, or setup differs between sessions.
---

# Codespaces Environment

## Goal
A fresh codespace reaches a passing verify chain from committed config alone.

## Steps
1. Print versions first: rustc, cargo, wasm-pack, node, npm.
2. Compare against rust-toolchain.toml and .devcontainer/devcontainer.json.
3. Encode every install in devcontainer features or postCreateCommand.
4. Source the Cargo environment in command chains until PATH is guaranteed.
5. Forward port 5173 for Vite dev and 4173 for Vite preview.
6. Put secrets in Codespaces secrets. Never commit them to the repo.
7. Rebuild the container after any devcontainer edit, then recheck versions.
8. Enable prebuilds only after setup is stable and verified.

    . "$HOME/.cargo/env" && rustc --version && cargo --version
    wasm-pack --version && node --version && npm --version

## Rules
- Installs under the home directory are temporary. Committed config is truth.
- No machine-local paths in repo config, except the workspace root.
- A missing tool is a devcontainer bug, not a reason for a one-off install.
- Port visibility stays private unless the maintainer asks to share.

## Done when
- Versions print in a fresh terminal with no manual setup.
- The forwarded Vite port opens and reports WASM ready.
