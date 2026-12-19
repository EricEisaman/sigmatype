---
name: end-of-session-summary
description: Define SigmaType repo state before handoff. Use when a session nears close, the user signals wrap up or pause, a substantial task completes, or context runs low.
---

# End of Session Summary

## When to use

- The user signals wrap up, pause, handoff, or session end.
- A substantial task is complete and the next action is not yet started.
- Context, time, or attention is running low.
- Before a checkpoint, final response, or transfer to another agent.

## Gather evidence

Run ./summary from the repo root. Then check the relevant issue or issues,
the latest workflow or live site when deployment changed, and the exact
verification commands actually run during the session.

Do not infer state that evidence does not support. Local is not pushed.
Built is not deployed. Fixed is not closed. Passed earlier is not passed now.

## Before summarizing

- Update the relevant issue with evidence so the summary and tracker agree.
- Open a new issue for any unrecorded blocker or follow-up after duplicate search with github-issues.
- Use codespaces-checkpoint when committing, pushing, or handing off work in progress.
- Use codespaces-memory when a durable environment fact was learned.
- If UI changed and user-assisted local e2e is pending, state that plainly and instruct the human to run ./dev, forward port 5173, and complete ./user-e2e plus issue-specific steps.

## Summary shape

Current state:
- Goal alignment: how the session moved SigmaType toward the top-level goals.
- Product state: what the editor, storage, export, explorer, or publish flow can do now.
- Code state: branch, HEAD, committed work, uncommitted files, ahead or behind status.

Completed:
- Concrete changes made this session, with commit hashes when they exist.

Verification:
- Commands actually run and their result by level: ./smoke, ./e2e, user-assisted local e2e PASS or FAIL or pending, verify, workflow run, or live check.
- Anything not verified, named plainly.

Issues:
- Issues updated, closed, opened, or still blocking.
- The highest-priority unblocked issue when known.

Deployment:
- Local only, pushed, workflow status, Pages status, and live evidence as separate facts.

Next action:
- One recommended next step, plus any human visual check still needed.

## Accuracy rules

- Cite commit hashes, issue numbers, workflow run ids, and commands when available.
- Name uncommitted files instead of calling the repo clean.
- Separate done, verified, pushed, deployed, and closed.
- Keep the summary brief unless the user asks for detail.

## Test evidence levels

- Report smoke, automated e2e, user-assisted local e2e, full verify, workflow, and live check as separate facts.
- Pending user-assisted local e2e is a blocker or next action for UI work, not a pass.
