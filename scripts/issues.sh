#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"

case "${1:-list}" in
  list)
    gh issue list --state open --limit 20
    ;;
  all)
    gh issue list --state all --limit 20
    ;;
  search)
    shift
    gh issue list --state all --limit 20 --search "$*"
    ;;
  view)
    shift
    gh issue view "$1" --comments
    ;;
  labels)
    gh label list --limit 50
    ;;
  *)
    echo "Usage: bash scripts/issues.sh list|all|search QUERY|view NUMBER|labels" >&2
    exit 2
    ;;
esac
