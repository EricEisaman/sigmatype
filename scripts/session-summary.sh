#!/usr/bin/env bash
set -u
cd "$(dirname "$0")/.." || exit 1

printf 'SigmaType session summary evidence
'
printf 'Generated: '
date -u '+%Y-%m-%dT%H:%M:%SZ'

printf '
Branch and HEAD
'
git branch --show-current
git log -1 --oneline --decorate

printf '
Branch status
'
git status --short --branch

printf '
Working tree
'
status="$(git status --short)"
if [ -n "$status" ]; then
  printf '%s
' "$status"
else
  printf 'clean
'
fi

printf '
Unstaged diff stat
'
unstaged="$(git diff --stat)"
if [ -n "$unstaged" ]; then
  printf '%s
' "$unstaged"
else
  printf 'none
'
fi

printf '
Staged diff stat
'
staged="$(git diff --cached --stat)"
if [ -n "$staged" ]; then
  printf '%s
' "$staged"
else
  printf 'none
'
fi

printf '
Recent commits
'
git log --oneline -5

printf '
Open issues
'
if command -v gh >/dev/null 2>&1; then
  ./issues list 2>/dev/null || printf 'Open issues unavailable from gh.
'
else
  printf 'gh unavailable.
'
fi

printf '
Latest workflow runs
'
if command -v gh >/dev/null 2>&1; then
  gh run list --limit 3 2>/dev/null || printf 'Workflow runs unavailable from gh.
'
else
  printf 'gh unavailable.
'
fi

printf '
Evidence reminders
'
printf 'Verification: list commands actually run this session. This script does not infer pass or fail.
'
printf 'Deployment: state pushed, workflow, Pages, and live evidence separately. Local build is not deployment.
'
printf 'Issues: update relevant issues before final summary so tracker and handoff agree.
'
