# SigmaType Intent

Purpose: a browser font editor. Rust and WASM own the font model, outline math,
project codec, validation, search, and export. TypeScript owns UI, canvas, storage.
Users: font designers and students building real fonts in the browser.

Non-negotiables:
- Real values only. No fake data, fallbacks, or placeholder success states.
- Project data uses a versioned envelope with magic, schema, length, and CRC.
- Corrupt or unsupported project data is rejected, never silently repaired.
- The first glyph is .notdef. Cmap ids stay in range. Invalid codepoints are flagged.
- Export validation runs before TTF, OTF, or WOFF2 compilation.
- WASM stays small: release opt-level s, LTO, one codegen unit, stripped.
- wasm-pkg and dist are generated artifacts, never hand-edited or committed.
- GitHub Pages deploys from GitHub Actions after tests and builds pass.

Vocabulary: use GLOSSARY.md terms verbatim.
Ambiguity: ask the maintainer one question at a time. Do not guess intent.
Verification: scripts/verify.sh for the full chain and scripts/e2e.sh
before deploy. Skills decide when and why; scripts execute repeatable
commands.

Token boundary: Codespaces push access is not repo admin access. Use the codespaces-token-access skill before retrying forbidden settings APIs or proposing a PAT.

Issue tracking: use github-issues for blocked work, bugs, decisions, and follow-ups that must survive the session. Search before creating and close only with evidence.

Agent start protocol: align with the top-level goals, instruct the human to inspect the ./dev page on forwarded port 5173 and suggest improvements, examine outstanding issues with ./issues before choosing work, track active work in the relevant issue, fix in priority order unless directed otherwise, and open new issues for discovered blockers, human suggestions, or follow-ups.

Session close protocol: as a session nears its close, use the end-of-session-summary skill and ./summary to define goal alignment, product state, code state, verification, issues, deployment, blockers, and the next action before handoff.

Testing protocol: verify-sigmatype owns the test ladder. ./smoke proves the dev-server path serves, ./e2e proves automated WASM and preview checks, and user-assisted local e2e on ./dev port 5173 proves browser behavior with human feedback. Do not claim browser e2e passed from curl or Node checks.

## Font design best practices

SigmaType follows professional font-design practice: plan coverage, build OpenType alternates, set consistent metrics, use clear naming and metadata, draw with overshoot and optical corrections, space before kerning, keep outlines clean, build consistent components, proof at real sizes and contexts, and plan family QA before release. The enforcement checklist lives in .agents/skills/font-design-best-practices/SKILL.md.

## MCP integration

Local and online agents should design and export fonts through the same Rust WASM core as the browser app. GitHub Pages publishes stable agent manifest and WASM assets; the local MCP server bridges stdio agents to those live assets, browser agents use a narrow page bridge, and remote MCP HTTP requires a real hosted server. The checklist lives in .agents/skills/mcp-integration/SKILL.md.
