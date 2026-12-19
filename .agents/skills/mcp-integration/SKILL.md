---
name: mcp-integration
description: Design and maintain clean MCP access to SigmaType for local and online agents. Use when adding agent tools, the browser bridge, the agent manifest, stable GitHub Pages agent assets, the local MCP server, remote MCP hosting notes, or MCP smoke tests.
---

# MCP Integration

## Goal
Agents use the same Rust WASM font core as the browser app to design, inspect, extend, validate, save, and export fonts.

## Architecture rules
1. GitHub Pages is static. It publishes the app, manifest, and WASM assets. It does not host MCP transport.
2. Publish stable unhashed agent assets under agent/: manifest.json, sigma_wasm.js, sigma_wasm_bg.wasm.
3. Browser agents use window.SigmaTypeAgent.call or postMessage JSON-RPC with request ids, structured errors, and explicit origin checks.
4. Local agents use the mcp/ stdio server. It fetches SIGMATYPE_AGENT_URL, defaulting to the live GitHub Pages manifest, then initializes the fetched WASM.
5. Remote MCP HTTP requires a real server or worker hosting the same MCP server. Say this plainly in docs.
6. MCP tools map one to one to WASM API calls. Do not duplicate font logic in TypeScript or Node.
7. No silent fallback from live assets to local assets. Source selection is explicit and errors are real.
8. Export tools return real font bytes only. Before export lands, return structured unavailable errors.

## Tool design
- Read tools: get_font_summary, search_glyphs, get_glyph, validate_font, proof_text.
- Write tools: import_font_base64, add_glyph, set_metadata, set_metrics, rename_glyph, set_advance, set_sidebearings, replace_glyph_contours, add_component, set_anchor, set_kerning, set_feature.
- Output tools: encode_project_base64, export_font_base64.
- Every write tool returns the updated summary or glyph detail so agents can verify state.
- Apply font-design-best-practices to coverage, metrics, naming, spacing, outlines, components, proofing, and QA tools.

## Security
- No eval, no arbitrary JavaScript, no arbitrary filesystem paths in remote mode.
- Enforce import size limits.
- Validate method names, params, codepoints, glyph ids, and origins.
- Never print tokens.

## Verification
- MCP smoke lists tools and calls summary, search, add glyph, and encode project.
- Fixture font import through MCP matches browser import results.
- Live manifest check runs after GitHub Pages deployment.
- Export check waits for real export and validates returned bytes.

## Done when
- Local agent setup is documented and smoke tested.
- Browser bridge behavior matches MCP tool behavior.
- Live asset URLs are stable and versioned in the manifest.
- Remaining design or export gaps are tracked in GitHub issues.
