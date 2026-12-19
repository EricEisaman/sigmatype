---
name: codespaces-memory
description: Manage RAM and disk in 【entity-GitHub¦canonical_name=GitHub】 Codespaces. Use when builds are killed, exit code 137 appears, the editor or terminal lags, disk fills, target or node_modules grows, or before running Rust, wasm-pack, and Vite together.
---

# Codespaces Memory

## Goal
Heavy builds finish without OOM kills or disk exhaustion.

## Steps
1. Run the report script before diagnosing from guesswork.
2. Stop Vite dev or preview servers before Rust or wasm-pack builds.
3. Run test, clippy, wasm-pack, and web build sequentially, never in parallel terminals.
4. When RAM is tight, prefix Cargo commands with CARGO_BUILD_JOBS=2.
5. Check du output before deleting anything. Largest first: target, node_modules.
6. Prune web/dist freely. It is generated.
7. Use cargo clean only when disk is critical. Rebuilds cost time and RAM.
8. Rerun the report, then the verify-sigmatype chain.

    bash scripts/memory.sh
    CARGO_BUILD_JOBS=2 cargo test --workspace

## Rules
- One heavy process at a time: rustc, wasm-opt, Vite, and the editor compete.
- Release wasm-pack build is the heaviest step. Do not overlap it.
- Never delete uncommitted source to free space. Generated output only.
- Record free RAM and disk from the report before suggesting a bigger machine.
- Exit code 137 or the word Killed means OOM until proven otherwise.

## Done when
- The report shows RAM and disk headroom.
- The verify chain completes with no Killed process.

## Script choice

- Run bash scripts/memory.sh before heavy builds and after exit code 137.
- scripts/lib.sh defaults CARGO_BUILD_JOBS to 2 for scripted builds.
- Stop ./dev or scripts/preview.sh before scripts/verify.sh, ./smoke, or ./e2e. User-assisted local e2e is the exception because it requires ./dev on port 5173.
