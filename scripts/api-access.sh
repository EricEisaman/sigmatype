#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"

echo "== gh auth status =="
gh auth status || true
echo
echo "== repository permission =="
gh repo view --json nameWithOwner,viewerPermission || true
echo
echo "== Pages API =="
REPO="$(gh repo view --json nameWithOwner --jq .nameWithOwner 2>/dev/null || true)"
if test -n "$REPO"; then
  gh api "repos/$REPO/pages" || true
else
  echo "repo name unavailable"
fi
echo
echo "== latest workflow run =="
gh run list --limit 1 || true
echo
echo "Token values are never printed by this script."
