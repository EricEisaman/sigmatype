# SigmaType Scripts

Run from the repo root in GitHub Codespaces. Human entry points are ./dev, ./verify,
./smoke, ./e2e, ./user-e2e, ./issues, and ./summary. Scripts are sequential
and memory-aware: Cargo defaults to 2 build jobs unless CARGO_BUILD_JOBS
is set.

| Script | Purpose |
| --- | --- |
| scripts/dev.sh | Build WASM if missing, install web deps if missing, run Vite dev on port 5173 |
| scripts/preview.sh | Build WASM and production shell, run Vite preview on port 4173 |
| scripts/smoke.sh | Dev-server smoke: build WASM, start Vite dev on port 5174, curl index, entry module, favicon, and WASM assets |
| scripts/e2e.sh | Pre-deploy e2e: build WASM, assert WASM values in Node, build shell, serve dist, assert WASM-ready DOM in headless Chromium |
| scripts/e2e-wasm.mjs | Node assertions against the generated WASM package, run by scripts/e2e.sh |
| scripts/e2e-browser.mjs | Headless Chromium assertions against served dist, run by scripts/e2e.sh |
| scripts/session-summary.sh | Read-only repo state evidence for end-of-session handoff, run by ./summary |
| scripts/publish-sample.mjs | Regenerate the published sigma-scholar sample font, CSS, and metadata from the WASM core |
| scripts/lib.sh | Shared shell helpers: Cargo environment, build job limit, port cleanup |
| scripts/install-wasm-pack.sh | Install pinned wasm-pack 0.15.2 release tarball into ~/.cargo/bin |
| scripts/build-agent-assets.mjs | Copy stable agent WASM assets and manifest into web/dist/agent during web build |
| scripts/mcp-smoke.mjs | Spawn mcp/server.mjs against local agent assets and call font tools over stdio |
| scripts/user-e2e.sh | Print the user-assisted local dev server browser checklist |
| scripts/verify.sh | Format check, test, clippy, WASM build, web build, git status |
| scripts/install-hooks.sh | Install repo pre-push hook by setting core.hooksPath to .githooks |
| .githooks/pre-push | Block push on dirty tracked tree, then run ./verify and ./e2e |
| scripts/build-wasm.sh | Build sigma-wasm into web/src/wasm-pkg |
| scripts/memory.sh | RAM, disk, generated sizes, top processes, listening ports |
| scripts/check-live.sh | Curl the GitHub Pages URL and assert SigmaType shell markers |
| scripts/api-access.sh | Token-safe gh auth, repo permission, Pages API, and workflow diagnosis |
| scripts/issues.sh | Read-only issue list, search, view, and label helper |

Typical human flow from the repo root:

    ./dev
    ./verify
    ./e2e

./dev starts the Vite dev server on port 5173. At the start of a work
session, run ./smoke when code or scripts changed, inspect the forwarded
page through user-assisted local e2e, and suggest improvements before
implementation. ./verify runs format check, tests, Clippy, WASM build, and web build. ./e2e runs automated pre-deploy checks and exits. Run bash scripts/install-hooks.sh once per clone; the pre-push hook blocks dirty tracked changes and reruns ./verify plus ./e2e before any push.
./user-e2e prints the human browser checklist and report format.

Forward port 5173 for dev or 4173 for preview in the Codespaces Ports tab.
Stop the dev server before running e2e or verify so builds do not compete
for RAM.

./summary runs scripts/session-summary.sh, a read-only evidence report for
end-of-session handoff. It prints branch, HEAD, working tree, diff stats,
recent commits, open issues, and latest workflow runs when gh can read them.

Smoke and user-assisted checks are different evidence. ./smoke proves the
dev-server path serves on port 5174. User-assisted local e2e proves browser
behavior on ./dev port 5173 with human feedback. Neither replaces ./e2e.
