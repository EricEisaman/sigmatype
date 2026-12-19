# SigmaType Glossary

- Glyph: one named character shape with unicodes, advance, and contours.
- .notdef: glyph 0, shown for missing characters. Always first.
- Cmap: map from Unicode codepoint to glyph id.
- Units per em: design grid size, stored on Metrics. Default 1000.
- Advance: horizontal distance the pen moves after a glyph.
- Contour: ordered outline points, open or closed.
- Winding: signed direction of a contour control polygon.
- Envelope: project byte wrapper with SIGT magic, schema, length, CRC, payload.
- Schema version: project format version inside the envelope. Current value 1.
- Tag: normalized lowercase search label, for example greek or math-symbols.
- Export format: TTF, OTF, or WOFF2 output target.
- Shell: TypeScript UI and canvas around the WASM core.
- wasm-pkg: generated wasm-bindgen output consumed by the shell.

**Convenience script**: A committed executable in scripts/ that owns a repeatable command chain. A skill decides when and why to run it; the script decides how.

**Integration token**: The scoped token GitHub provides to tools in a Codespace. It can allow git and gh operations without allowing repo admin APIs. See codespaces-token-access.

**Issue**: A durable project record for a bug, blocked task, decision, or follow-up, with evidence and acceptance criteria. See github-issues.
