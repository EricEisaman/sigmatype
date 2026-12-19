---
name: paste-safe-terminal
description: Deliver code through chat paste into a Codespaces terminal without corruption. Use when giving any command block, heredoc, Rust edit, TypeScript edit, HTML, SVG, or config change in this repo.
---

# Paste-Safe Terminal

## Goal
One paste-ready command block lands exactly as written, per INTENT.md.

## Steps
1. Give exactly one command block, then wait for the maintainer output.
2. Avoid literal bracketed slice and array patterns; paste has dropped them.
3. Construct needed brackets in Python with chr(91) and chr(93).
4. Avoid literal HTML and SVG tags in heredocs; paste has mangled them.
5. Build tags in Python with chr(60) and chr(62), or use XML and DOM APIs.
6. Write files with Python pathlib. Assert exact replacement targets exist.
7. Scan Rust after edits for bare ampersand parameters and empty Vec::from calls.
8. End the chain with git status --short.

## Rules
- Fix only the reported error. No unrelated edits in the same block.
- Do not guess struct fields or file contents. Grep definitions first.
- When paste corrupts a new pattern, add that pattern to the scan step.
- Keep commands runnable from /workspaces/sigmatype.

## Done when
- The scan prints no suspicious lines.
- The verify-sigmatype chain passes, or the first real error is reported.

## Script choice

- Prefer ./dev, ./smoke, ./e2e, ./user-e2e, ./issues, ./summary, or a committed script in scripts/ over pasting a long command chain again.
- When the same chain repeats, add or extend a script and update the relevant skill in the same checkpoint.
- Keep one-off inspection commands short and end edit chains with git status --short.

## User-assisted test instructions

- Give one terminal action at a time: ./smoke, then ./dev, then forward port 5173.
- State the checklist and report format before waiting.
- Wait for PASS, FAIL, screenshot, console errors, or suggestions before claiming browser behavior.
