---
name: verify-sigmatype
description: Verify SigmaType changes with scripts/verify.sh and scripts/e2e.sh. Use when finishing any Rust, WASM, web, config, or deploy change, and when tests, clippy, wasm-pack, or the web build fail.
---

# Verify SigmaType

## Goal
Prove the change with commands, per INTENT.md verification.

## Steps
1. Source the Cargo environment in the same shell.
2. Run formatting, tests, and clippy for the whole workspace.
3. Rebuild wasm-pkg when sigma-wasm or its dependencies changed.
4. Build the web shell when TypeScript, HTML, CSS, or wasm-pkg changed.
5. End with git status --short.

    cd /workspaces/sigmatype && . "$HOME/.cargo/env"
    bash scripts/verify.sh
    ./e2e

## Rules
- Fix the first error only, then rerun the full chain.
- A partial pass is not done. Say which stage failed.
- Never edit generated wasm-pkg or dist output to make a build pass.

## Done when
- Every command above exits zero in one chain.

## Script choice

- Run scripts/verify.sh after Rust, WASM, web, or config changes.
- Run ./e2e before a deploy push or when WASM exports change.
- Use direct cargo, wasm-pack, or npm commands only to isolate a failing stage, then rerun the script.
