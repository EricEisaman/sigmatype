---
name: ui-best-practices
description: Design and polish SigmaType interface components. Use when changing tabs, buttons, sliders, text inputs, editor layout, mobile navigation, or visual hierarchy in the web shell.
---

# UI Best Practices

## Tabs
- Highlight the active tab clearly with weight, color, and an underline or inset rule.
- Limit mobile bottom tabs to five primary destinations; group secondary stages inside their tab.
- Keep icon style consistent: one family, stroke weight, and size.
- Use short parallel labels, preferably single nouns.
- Do not hide critical navigation behind a menu.

## Buttons
- Make one primary action most prominent per view; style secondary actions quietly.
- Start labels with verbs. Avoid vague Yes or No for destructive dialogs.
- De-emphasize dangerous actions and confirm irreversible actions.
- Keep shape, radius, padding, and states consistent everywhere.
- Pad horizontally about double the vertical padding.
- Make the whole button clickable and group by function.
- Show hover, pressed, focus, disabled, and loading feedback.

## Sliders
- Use sliders for exploration, not precision.
- Use a wide track, large thumb, and generous padding.
- Show the value in real time.
- Offer a numeric input fallback for precise or integer values.

## Text Inputs
- Place labels above fields.
- Keep labels short.
- Use specific example placeholders, not repeated labels.
- Do not rely on placeholders as the only label.
- Choose the right input type and match field height to the main button.

## SigmaType Application
- Editor tabs: Tools, Backdrop, Workflow, View, Export, Publish.
- Workflow stage buttons are rounded rectangles, not oval pills.
- Glyph fill, backdrop opacity, and backdrop scale show percent values while dragging.
- Clear backdrop stays visually quieter than primary editing actions.
