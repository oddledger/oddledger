#!/usr/bin/env bash
# Create the "Protect main" ruleset from .github/rulesets/protect-main.json.
#
#   REPO=oddledger/oddledger scripts/apply-ruleset.sh
#
# Rulesets on a free organization's repository need the repository to be
# public. Needs the GitHub CLI, signed in as an admin of the repository.
set -euo pipefail
REPO="${REPO:-oddledger/oddledger}"
FILE="$(cd "$(dirname "$0")/.." && pwd)/.github/rulesets/protect-main.json"
gh api -X POST "repos/$REPO/rulesets" --input "$FILE" --jq '"created ruleset \(.id): \(.name)"'
