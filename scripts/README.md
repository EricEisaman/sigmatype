# SigmaType Scripts

Run from the repo root in GitHub Codespaces. Scripts are sequential and
memory-aware: Cargo defaults to 2 build jobs unless CARGO_BUILD_JOBS is set.

| Script | Purpose |
| --- | --- |
| scripts/dev.sh | Build WASM if missing, install web deps if missing, run Vite dev on port 5173 |
| scripts/preview.sh | Build WASM and production shell, run Vite preview on port 4173 |
| scripts/e2e.sh | Pre-deploy e2e: build WASM, assert WASM values in Node, build shell, serve dist, curl index, favicon, and WASM asset |
| scripts/verify.sh | Format, test, clippy, WASM build, web build, git status |
| scripts/build-wasm.sh | Build sigma-wasm into web/src/wasm-pkg |
| scripts/memory.sh | RAM, disk, generated sizes, top processes, listening ports |
| scripts/check-live.sh | Curl the GitHub Pages URL and assert SigmaType shell markers |

Typical pre-deploy flow:

    bash scripts/e2e.sh
    bash scripts/dev.sh

Forward port 5173 for dev or 4173 for preview in the Codespaces Ports tab.
Stop the dev server before running e2e or verify so builds do not compete
for RAM.
