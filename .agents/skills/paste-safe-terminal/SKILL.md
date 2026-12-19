---
name: paste-safe-terminal
description: Deliver code through chat paste into a Codespaces terminal without corruption, and recover cleanly from human-assisted paste, echo, truncation, and visual-check failures. Use when giving any command block, heredoc, Rust edit, TypeScript edit, HTML, SVG, config change, or browser check in this repo.
---

# Paste-Safe Terminal

## Goal
One paste-ready command block lands exactly as written, per INTENT.md.

## Steps
1. Give exactly one command block, then wait for the maintainer output.
2. Avoid literal bracketed slice, array, and vec macro payload patterns; paste has dropped them, including slice types and vec payloads.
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


## Human-assisted paste failure protocol

- Treat terminal echo as untrusted. Interleaved echo, merged prompt fragments, and partial heredoc echo do not prove file contents.
- Keep one block small enough to inspect. Split multi-file work into checkpoints such as Rust core, then UI, then tests.
- Avoid literal slice types, vec macro payloads, array literals, HTML tags, template literals, command substitution, nested heredocs, and smart punctuation in pasted code.
- Construct sensitive characters with chr codes in Python, or move repeatable work into a committed script under scripts/.
- Before a risky edit, know the git status. After the edit, scan for bare ampersand parameters, vec macro followed by comma, empty Vec::from calls, missing closing tags, duplicated prompt fragments, and truncated lines.
- Verify with exact line ranges, grep definitions, formatter, compiler, or tests. Never claim success from echo alone.
- Human output may truncate. Ask for the first error block or specific line ranges, not whole logs, and wait for the prompt to return.
- Separate terminal success from browser success. A passing command is not a visual PASS; request screenshot, console text, or explicit PASS and FAIL notes.
- Recovery order: stop feature work, inspect exact corrupted lines, repair only corrupted tokens, rerun the smallest failing check, then record the new pattern in this skill.
- If the same paste pattern fails twice, stop pasting that shape. Use a committed script, a smaller replacement, or character-code construction.

## Markup leak into code blocks

- Never let tool-call or markup lines enter a code block.
- Leaked closing parameter, invoke, or function-call
  tag lines inside a block paste as shell and fail with
  repeated syntax error near unexpected token newline.
- Three identical newline syntax errors after a clean
  looking command means leaked markup, not bad shell.
- Never end a message with the code block. Put a short
  prose line after the block so any leaked trailing
  markup lands outside the copyable block.
- Before sending, re-read the block. Every line inside
  the fences must be shell the maintainer should run.
- If a leak is reported, stop, name it, resend the one
  clean command, and confirm with a manual echo test.
