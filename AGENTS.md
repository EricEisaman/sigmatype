# SigmaType Agent Notes

- Work only in GitHub Codespaces.
- Give one paste-ready command block, then wait for output before advancing.
- Read .agents/skills/INTENT.md and .agents/skills/GLOSSARY.md before design changes.
- Use paste-safe-terminal for every command block.
- Use verify-sigmatype before claiming any change is done.
- Use wasm-api-change when Rust exports or UI values from WASM change.
- Use pages-deploy only when the maintainer explicitly asks to deploy.
- Use codespaces-memory when builds are killed, lag, or disk fills.
- Use codespaces-environment when tools or forwarded ports break.
- Use codespaces-checkpoint only when the maintainer asks to commit or push.
- Skills decide when and why; scripts/ executes repeatable workflows.
- Human entry points: ./dev starts the dev server on port 5173; ./e2e runs automated pre-deploy checks.
- Prefer scripts/preview.sh, scripts/verify.sh, scripts/build-wasm.sh, scripts/memory.sh, and scripts/check-live.sh over ad hoc chains.
- No fakes, fallbacks, or placeholder success. Show real API values or a real error.
- Fix only the reported issue. Do not guess struct fields; grep definitions first.

## Token and API access

- For gh 403, Pages settings, secrets, environments, or Actions token permission failures, use .agents/skills/codespaces-token-access/SKILL.md.
- Run bash scripts/api-access.sh for a token-safe diagnosis. Never print token values.

## Issue tracking

- For blocked work, bugs, decisions, or follow-ups that need durable tracking, use .agents/skills/github-issues/SKILL.md.
- Search existing issues before creating one. Close only with commit and verification evidence.
