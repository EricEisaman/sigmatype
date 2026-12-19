---
name: wasm-api-change
description: Change the sigma-wasm JavaScript API or shell values sourced from it. Use when adding or renaming exported Rust functions, updating main.ts imports, or showing font, codec, export, or search values in the UI.
---

# WASM API Change

## Goal
Rust exports, generated wasm-pkg, TypeScript imports, and DOM ids move together.

## Steps
1. Grep sigma-model struct definitions before referencing any field.
2. Keep Font internal to Rust. Export scalars, String, or byte vectors.
3. Use Option of String for optional text crossing the boundary.
4. Add or update the sigma-wasm unit test for every exported value.
5. Regenerate wasm-pkg with bash scripts/build-wasm.sh. Never hand-edit generated files.
6. Update main.ts imports and index.html element ids in the same change.
7. Show a loading state until init resolves and an error state on rejection.
8. Run the verify-sigmatype chain.

## Rules
- No hardcoded font values in the shell once WASM can supply them.
- Default font data comes from sigma-wasm default_font, not TypeScript copies.
- Byte payloads cross as Uint8Array. Decode magic and length in the shell.

## Done when
- Rust tests cover the exported values.
- The web build passes against freshly generated wasm-pkg.

## Script choice

- Update scripts/e2e-wasm.mjs when exported names or expected values change.
- Run ./smoke and ./e2e to serve the dev path, execute the regenerated WASM in Node, and serve dist.
- If visible behavior changed, ask the human to complete user-assisted local e2e on ./dev port 5173 and record the result.
- Run bash scripts/verify.sh before checkpointing the API change.

## Test gates

- Node WASM assertions prove exported values.
- Smoke proves the dev server serves the regenerated WASM assets.
- User-assisted local e2e proves the browser shell uses the API as the human sees it.
