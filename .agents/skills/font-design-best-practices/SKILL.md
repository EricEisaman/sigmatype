---
name: font-design-best-practices
description: Enforce professional font and glyph design practices in SigmaType. Use when designing or reviewing coverage, glyph editing, metrics, naming, metadata, outlines, spacing, kerning, components, anchors, OpenType features, proofing, family consistency, validation, import, export, or release work.
---

# Font Design Best Practices

## Goal
SigmaType helps designers make real fonts, not only draw isolated glyphs. Every feature must support professional type-design craft with model, validation, proofing, import, export, or test evidence.

## Adherence protocol
1. Before choosing work, map the feature to the practices below.
2. State which practices are advanced, which are untouched, and which known gaps remain.
3. Do not claim a practice is satisfied by a label or placeholder. Require editable model data, validation, proofing, import or export behavior, or automated tests.
4. When import or export cannot preserve a practice, show a clear warning and track the gap in a GitHub issue.
5. Prefer spacing, metrics, naming, and coverage correctness before decorative editor features.

## The 10 practices

### 1. Plan character coverage first
- Provide coverage sets for languages, loanword diacritics, names, numerals, punctuation, symbols, and typographic marks.
- Show mapped, missing, and duplicate codepoints.
- Make extending an existing font easy: open, inspect, add blank or cloned glyphs, then continue to save and export.
- Evidence: coverage report, missing glyph list, import cmap, extend glyph flow, tests.

### 2. Build smart-font features for alternates
- Support old-style numerals, tabular numerals, contextual alternates, ligatures, stylistic alternates, and language features through OpenType rules.
- Import warnings must say when GSUB or GPOS data is not preserved.
- Evidence: feature model, feature editor, export tables, shaping proof, tests.

### 3. Set consistent design metrics
- Fix units per em, ascender, descender, cap height, x-height, line gap, and platform line metrics early.
- Warn when metrics risk clipping or uneven line spacing.
- Current gap: model metrics need cap height and x-height before this practice is complete.
- Evidence: metrics model, guides, validation, export metrics, tests.

### 4. Use clear glyph naming and metadata
- Follow Adobe Glyph List naming where practical and assign correct Unicode values.
- Preserve family, style, designer, license, version, and naming metadata on import.
- Warn on duplicate codepoints, missing Unicode values for encoded glyphs, and nonstandard names that may break software compatibility.
- Evidence: import metadata, glyph browser, naming validation, export name table, tests.

### 5. Draw with overshoot and optical corrections
- Show baseline, cap height, x-height, and overshoot guides.
- Round glyphs such as O, C, and S should overshoot slightly.
- Support stem contrast checks so horizontals can be thinner than verticals while looking equal.
- Evidence: guides, outline measurements, proofing at size, validation hints.

### 6. Space before kern
- Set advance widths and sidebearings with a consistent rhythm across the alphabet before kerning.
- Provide spacing strings and rhythm views.
- Add kerning only for problem pairs, with classes or groups where possible.
- Evidence: advance and sidebearing editing, spacing proof, kern classes, GPOS or kern export, tests.

### 7. Keep outlines clean
- Put nodes on extrema, use as few points as practical, keep handles smooth, and remove or deliberately fix overlaps.
- Validation should flag missing extrema, excessive points, kinked handles, self-intersections, and wrong contour direction.
- Evidence: outline editor, cleanup tools, validation report, rendering tests.

### 8. Build consistent components
- Make accents from anchors and composites.
- Reuse shared stems, bowls, serifs, and other repeated shapes.
- Current gap: imported composite glyphs are flattened in the first import slice, so component preservation remains tracked work.
- Evidence: component model, anchor editor, composite glyphs, import preservation, export components, tests.

### 9. Test at real sizes and in real contexts
- Proof words and paragraphs, not isolated letters only.
- Check small text, display sizes, and screen rendering.
- Small text may need looser spacing and sturdier shapes.
- Evidence: proofing panel, size presets, sample text, browser visual checks, user-assisted PASS or FAIL notes.

### 10. Plan the family and QA before release
- Keep weights and widths interpolation compatible where variable or family design is supported.
- Keep styles consistent in metrics, naming, coverage, and features.
- Run outline, metric, naming, coverage, and OpenType validation.
- Test exported fonts on multiple platforms and version files clearly.
- Evidence: family checks, validation suite, export tests, platform checks, release notes.

## Known gaps to track
- Cap height and x-height metrics.
- OpenType layout, kerning, color, and variable-font preservation on import.
- Component and anchor preservation instead of flattening.
- Feature editing for alternates and ligatures.
- Spacing rhythm and kern class tools.
- Outline cleanup and extrema validation.
- Proofing panel for words, paragraphs, and real sizes.
- Interpolation compatibility and family QA.

## Done when
- The changed feature names the practices it advances.
- Remaining gaps are warned in product, documented here, or tracked in GitHub issues.
- Verification includes automated tests and, for visible behavior, a user-assisted browser check.
