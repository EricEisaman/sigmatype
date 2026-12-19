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
