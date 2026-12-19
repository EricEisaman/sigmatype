# SigmaType Agent Notes

## Start here

- Align with the top-level goals in README.md and .agents/skills/INTENT.md: browser font designer, Rust and WASM core, TypeScript shell, editor, storage, export, explorer, and publish flow.
- Near the beginning of a work session, run ./smoke when code or scripts changed, then instruct the human to run ./dev, forward port 5173, complete the user-assisted local e2e checklist, inspect the page, and suggest improvements. Wait for that feedback or an explicit proceed when visual quality is in scope.
- Before choosing work, examine outstanding issues with ./issues and search for duplicates with ./issues search "keywords". Record human-suggested improvements as issues after duplicate search.
- Track active work in the relevant issue. Comment with evidence, commits, workflow runs, and verification commands.
- Open a new issue for discovered bugs, blockers, improvements, or follow-ups that are not being fixed immediately.
- Fix outstanding issues in priority order unless the user directs otherwise. Do not leave known failures only in chat.
- Close issues only with commit and verification evidence.
- As a session nears its close, use the end-of-session-summary skill and run ./summary before defining the current repo state or handing off.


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
- Human entry points: ./dev starts the dev server on port 5173; ./smoke checks the dev-server path on port 5174; ./e2e runs automated pre-deploy checks; ./user-e2e prints the human browser checklist; ./issues lists outstanding work; ./summary prints handoff evidence.
- Prefer scripts/preview.sh, scripts/verify.sh, scripts/build-wasm.sh, scripts/memory.sh, and scripts/check-live.sh over ad hoc chains.
- No fakes, fallbacks, or placeholder success. Show real API values or a real error.
- Fix only the reported issue. Do not guess struct fields; grep definitions first.

## Token and API access

- For gh 403, Pages settings, secrets, environments, or Actions token permission failures, use .agents/skills/codespaces-token-access/SKILL.md.
- Run bash scripts/api-access.sh for a token-safe diagnosis. Never print token values.

## Issue tracking

- For blocked work, bugs, decisions, or follow-ups that need durable tracking, use .agents/skills/github-issues/SKILL.md.
- Search existing issues before creating one. Close only with commit and verification evidence.

## Font design best practices

Use .agents/skills/font-design-best-practices/SKILL.md for coverage, metrics, naming, outlines, spacing, kerning, components, OpenType features, proofing, family QA, import, export, and release work. Map each feature to the 10 practices, state remaining gaps, and track gaps in GitHub issues instead of hiding them.

## MCP integration

Use .agents/skills/mcp-integration/SKILL.md for agent tools, browser bridge, agent manifest, stable 【entity-GitHub¦canonical_name=GitHub】 Pages agent assets, local MCP server, and MCP smoke tests. 【entity-GitHub¦canonical_name=GitHub】 Pages is static: it publishes app and WASM assets, while MCP transport runs locally or on a real hosted server.
