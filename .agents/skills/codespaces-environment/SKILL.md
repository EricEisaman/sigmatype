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
5. Run ./smoke for automated dev-server smoke, then ./dev and forward port 5173 for user-assisted local e2e, or bash scripts/preview.sh and forward port 4173 for production preview.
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

## Script choice

- ./dev runs scripts/dev.sh, which builds WASM if missing and installs web deps if missing.
- scripts/smoke.sh builds WASM and serves Vite dev on port 5174 for automated smoke.
- scripts/preview.sh rebuilds WASM and dist before serving port 4173.
- Run bash scripts/memory.sh when ports, tooling, or container state look wrong.

## Token boundary

- If gh works for push but a settings API returns 403, use codespaces-token-access before changing auth.
- Run bash scripts/api-access.sh; never print token values.

## Session visual check

- Near the beginning of a work session, run ./smoke when code or scripts changed, then instruct the human to run ./dev, forward port 5173, complete user-assisted local e2e, inspect the page, and suggest improvements.
- Wait for that feedback or an explicit proceed when visual quality is in scope. If the human already gave a screenshot or direction, use that instead of blocking.
- Record suggested improvements in issues after duplicate search.
- Near session close, use end-of-session-summary and ./summary before handoff.

## User-assisted local e2e procedure

- Agent runs ./smoke first and fixes failures before asking the human to test.
- Agent gives ./user-e2e baseline plus issue-specific steps.
- Human runs ./dev, forwards port 5173, completes the checklist, and reports PASS or FAIL with suggestions.
- Agent records the result in the relevant issue and opens follow-ups after duplicate search.
