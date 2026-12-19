#!/usr/bin/env bash
. "$(dirname "$0")/lib.sh"
chmod +x .githooks/pre-push ./verify
git config core.hooksPath .githooks
git config --get core.hooksPath
