---
name: pages-deploy
description: Deploy SigmaType to GitHub Pages and verify the live site. Use only when the maintainer explicitly asks to deploy, publish, add the workflow, or check the live URL.
disable-model-invocation: true
---

# Pages Deploy

## Goal
GitHub Actions builds tested Rust, WASM, and web output, then deploys Pages.

## Steps
1. Workflow checks out the repo and installs Rust with the wasm32 target.
2. Install wasm-pack, then run cargo test and clippy with warnings denied.
3. Build wasm-pkg into web/src/wasm-pkg with wasm-pack target web.
4. Set up Node, run npm ci in web, then npm run build.
5. Upload web/dist as the Pages artifact and deploy with deploy-pages.
6. Set Pages source to GitHub Actions in repo settings.
7. Open the live URL and confirm the shell reports WASM ready.

## Rules
- Vite base stays ./ so project Pages paths resolve.
- Never commit dist or wasm-pkg. CI generates both.
- Workflow permissions: contents read, pages write, id-token write.
- One Pages concurrency group. Do not cancel an in-progress deploy.

## Done when
- The workflow run is green.
- The live page shows real sigma-wasm values, not loading or error state.

## Local scripts

- Before pushing a deploy change, run ./smoke and ./e2e. For UI changes, record user-assisted local e2e PASS, FAIL, or pending before push.
- To reproduce the production artifact locally, run bash scripts/preview.sh and forward port 4173.
- After the workflow succeeds, run bash scripts/check-live.sh.
- Do not treat ./dev as deploy proof; it serves the dev shell, not dist.

## Token boundary

- If configure-pages reports Pages site not found, enable Pages in repo settings; do not broaden workflow token permissions.
- If the gh Pages API returns 403 integration, use codespaces-token-access and run bash scripts/api-access.sh.

## Issue handoff

- If deploy is blocked by Pages settings or token access, use github-issues to record the workflow run ID and api-access summary.
- Never paste token values into an issue.

## Test gates

- Smoke and automated e2e are pre-push evidence.
- Workflow success and live check are deployment evidence.
- User-assisted local e2e is browser behavior evidence and does not replace live check.
