---
name: codespaces-checkpoint
description: Checkpoint work from Codespaces to 【entity-GitHub¦canonical_name=GitHub】. Use only when the maintainer explicitly asks to commit, push, checkpoint, stop, delete, or rebuild the codespace.
disable-model-invocation: true
---

# Codespaces Checkpoint

## Goal
No work exists only inside one codespace volume.

## Steps
1. Run git status --short and git diff --stat. Review every path.
2. Confirm target, node_modules, dist, and wasm-pkg are ignored.
3. Stage one coherent slice. Name the commit for the slice, not the session.
4. Commit, then push the branch to origin.
5. Confirm the remote branch contains the commit.
6. Only then rebuild, stop, or delete the codespace.

    git status --short
    git diff --stat

## Rules
- Uncommitted work dies with the codespace. Push before destructive actions.
- Never commit secrets, generated wasm-pkg, dist, or node_modules.
- Do not discard changes to make status clean without explicit instruction.
- Skills, AGENTS.md, and devcontainer config are source. Commit them.

## Done when
- Git status is clean or shows only intentional uncommitted work.
- The branch is pushed and the commit is visible on the remote.

## Script choice

- Run bash scripts/verify.sh before committing code or config changes.
- Before pushing a deploy change, run ./smoke and ./e2e.
- For UI, canvas, storage, or visible WASM behavior changes, record user-assisted local e2e PASS, FAIL, or pending. Do not claim browser e2e passed from curl or Node checks.
- When a script changes, update the relevant skill and AGENTS.md in the same checkpoint.
- Confirm new shell scripts stage as mode 100755 in git diff --cached --summary.

## Issue handoff

- Before checkpointing, examine ./issues, update the relevant issue, and open a new issue for blocked or out-of-scope follow-up instead of leaving it only in chat.
- Near session close, use end-of-session-summary and ./summary before final handoff.
- When closing an issue from a checkpoint, cite the commit and verification command.

## Test evidence gate

- Name the exact test levels run: smoke, automated e2e, user-assisted local e2e, full verify, workflow, or live check.
- Pending user-assisted local e2e blocks closing UI issues unless the human explicitly waives it.
