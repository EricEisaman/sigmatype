---
name: verify-sigmatype
description: Verify SigmaType changes with the test ladder: ./smoke for dev-server smoke, ./e2e for automated pre-deploy checks, user-assisted local e2e on ./dev for browser behavior, ./verify for the full chain, and live checks after deploy. Use when finishing any Rust, WASM, web, config, or deploy change, and when tests, clippy, wasm-pack, smoke, e2e, or the web build fail.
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
    ./verify
    ./e2e

## Rules
- Fix the first error only, then rerun the full chain.
- A partial pass is not done. Say which stage failed.
- Never edit generated wasm-pkg or dist output to make a build pass.

## Done when
- Every command above exits zero in one chain.

## Script choice

- Run ./verify after Rust, WASM, web, or config changes.
- Run ./verify and ./e2e before any push; ./e2e alone is not deploy proof.
- Run bash scripts/install-hooks.sh once per clone. Pre-push blocks dirty tracked changes and reruns ./verify plus ./e2e.
- Use direct cargo, wasm-pack, or npm commands only to isolate a failing stage, then rerun the script.

## Test ladder

- Smoke: ./smoke builds WASM, starts Vite dev on port 5174, and curls index, entry module, favicon, and WASM assets. It proves the dev-server path serves. It does not prove browser execution or visual quality.
- Automated e2e: ./e2e builds WASM, asserts WASM values in Node, builds the shell, serves dist preview on port 4173, and drives headless Chromium through scripts/e2e-browser.mjs to assert the WASM-ready DOM. It proves automated browser execution, not visual quality or human workflow judgment.
- User-assisted local e2e: human runs ./dev, forwards port 5173, completes ./user-e2e plus issue-specific steps, and reports PASS or FAIL with suggestions. Required for UI, canvas, storage, and visible behavior changes before closing the issue.
- Full verify: ./verify runs fmt check, Rust tests, clippy, WASM build, and web build.
- Live check: bash scripts/check-live.sh after Pages workflow success. Local smoke or e2e is not deployment evidence.

Selection rules:

- Docs or skills only: grep, diff, and status. Run ./smoke when entry points or scripts changed.
- Rust or WASM API: run verify, ./smoke, and ./e2e. Add user-assisted local e2e when visible behavior changes.
- UI, canvas, or storage: run ./smoke and ./e2e, then user-assisted local e2e before closing the issue.
- Deploy: run ./verify, ./smoke, and ./e2e before push, then workflow and live check after push.
- If the human is unavailable, mark user-assisted local e2e pending. Do not claim browser e2e passed from curl or Node checks.
