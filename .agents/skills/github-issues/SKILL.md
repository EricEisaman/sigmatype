---
name: github-issues
description: Use the GitHub Issues API through gh to search, open, comment on, label, edit, close, and reopen SigmaType project issues. Use when work is blocked, a bug or follow-up needs durable tracking, deploy or token failures need a record, or the user asks an agent to manage issues.
---

# GitHub Issues

Issues are durable project memory for bugs, blocked work, decisions, and
follow-ups. Do not open an issue instead of fixing a small in-scope change
now. Do open or update one when work is blocked, deferred, or needs evidence
preserved across sessions.

## Agent start protocol

- Read README intentions, AGENTS.md, INTENT, and GLOSSARY before choosing work.
- Instruct the human to inspect the ./dev page on forwarded port 5173 and suggest improvements. Record suggestions as issues after duplicate search.
- Run ./issues and search for duplicates before creating or starting work.
- Pick the highest-priority unblocked issue aligned with the top-level goals unless the user directs otherwise.
- Update the relevant issue before, during, and after a fix with evidence.
- Open a new issue for discovered work that will not be fixed immediately.
- Before an end-of-session summary, update relevant issues so the summary and tracker agree.

## Search before creating

Use the read-only helper first:

    ./issues list
    ./issues search "pages deploy"
    ./issues view NUMBER
    ./issues labels

Search all states for duplicates before creating. Check existing labels with
./issues labels. Do not invent a label that may not exist.
Check .github/ISSUE_TEMPLATE if present and follow it.

## Create

Confirm with the user before opening an issue unless they explicitly asked
for issue management or tracking. One issue should have one outcome.

Write the body to a file to avoid shell quoting damage:

    Context:
    What is happening and why it matters.

    Evidence:
    - Command, workflow run ID, commit, or trimmed log summary.
    - Never include token values or secrets.

    Acceptance criteria:
    - Observable outcome that proves the issue is done.

    Verification:
    - ./smoke, ./e2e, user-assisted local e2e, or the specific command that will prove the fix.

Then create it:

    gh issue create --title "Short outcome title" --body-file /tmp/sigmatype-issue.md

Add --label only for labels confirmed by ./issues labels.

## Manage

Comment with progress, evidence, or a decision:

    gh issue comment NUMBER --body-file /tmp/sigmatype-comment.md

Edit metadata only when it changes triage:

    gh issue edit NUMBER --add-label bug
    gh issue edit NUMBER --remove-label bug
    gh issue edit NUMBER --title "Clearer outcome title"

Link commits and workflow runs in comments. Use Fixes NUMBER in a commit
message only when that commit truly completes the issue on the default branch.

## Close and reopen

Close only with evidence:

    gh issue close NUMBER --reason completed --comment "Fixed in COMMIT. Verified with ./smoke and ./e2e. User-assisted local e2e: PASS, FAIL, or pending with reason."

Use --reason "not planned" only when the user decides not to do the work.
Reopen on regression with new evidence:

    gh issue reopen NUMBER --comment "Regressed in RUN_OR_COMMIT. Evidence: ..."

## API fallback

Prefer gh issue commands. Use gh api only when a field is not exposed:

    gh api repos/EricEisaman/sigmatype/issues --method GET -f state=all
    gh api repos/EricEisaman/sigmatype/issues/NUMBER --method PATCH -f state=closed -f state_reason=completed

If an issues API call returns 403, stop and use codespaces-token-access.
Run bash scripts/api-access.sh. Do not propose a PAT or gh auth login
without user approval.

## Test evidence

- Issue acceptance criteria name the required test levels from verify-sigmatype.
- UI, canvas, storage, and visible behavior issues require user-assisted local e2e PASS before closing, unless the human explicitly waives it.
- Record human suggestions as follow-up issues after duplicate search.
