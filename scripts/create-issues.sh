#!/usr/bin/env bash
# Open every starter issue in .github/starter-issues in one run.
#
# Each file starts with a "title:" line and a "labels:" line (comma
# separated), then a blank line, then the issue body in Markdown.
#
# Usage:
#   scripts/create-issues.sh                # opens issues in oddledger/oddledger
#   REPO=owner/name scripts/create-issues.sh
#   scripts/create-issues.sh --wave         # also adds the "Stellar Wave" label
#   scripts/create-issues.sh --dry-run      # prints what it would do
#
# Needs the GitHub CLI (gh), signed in with permission to open issues.
set -euo pipefail

REPO="${REPO:-oddledger/oddledger}"
DIR="$(cd "$(dirname "$0")/.." && pwd)/.github/starter-issues"
WAVE=0
DRY=0
for arg in "$@"; do
  case "$arg" in
    --wave) WAVE=1 ;;
    --dry-run) DRY=1 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

label_color() {
  case "$1" in
    "complexity: trivial") echo "c2e0c6" ;;
    "complexity: medium") echo "fbca04" ;;
    "complexity: high") echo "d93f0b" ;;
    "good first issue") echo "7057ff" ;;
    "Stellar Wave") echo "0e8a16" ;;
    *) echo "bfdadc" ;;
  esac
}

ensure_label() {
  local name="$1"
  if [ "$DRY" = 1 ]; then echo "label: $name"; return; fi
  # 422 means the label already exists, which is fine.
  gh api "repos/$REPO/labels" -f name="$name" -f color="$(label_color "$name")" >/dev/null 2>&1 || true
}

declare -A seen=()
files=("$DIR"/*.md)
for f in "${files[@]}"; do
  IFS=',' read -ra labels <<<"$(sed -n 's/^labels: //p' "$f" | head -1)"
  for l in "${labels[@]}"; do
    l="$(echo "$l" | xargs)"
    [ -n "$l" ] && [ -z "${seen[$l]:-}" ] && { ensure_label "$l"; seen[$l]=1; }
  done
done
[ "$WAVE" = 1 ] && ensure_label "Stellar Wave"

for f in "${files[@]}"; do
  title="$(sed -n 's/^title: //p' "$f" | head -1)"
  body="$(awk 'found {print} /^$/ && !found {found=1}' "$f")"
  args=(-f title="$title" -f body="$body")
  IFS=',' read -ra labels <<<"$(sed -n 's/^labels: //p' "$f" | head -1)"
  for l in "${labels[@]}"; do
    l="$(echo "$l" | xargs)"
    [ -n "$l" ] && args+=(-f "labels[]=$l")
  done
  [ "$WAVE" = 1 ] && args+=(-f "labels[]=Stellar Wave")
  if [ "$DRY" = 1 ]; then
    echo "issue: $title"
  else
    url="$(gh api "repos/$REPO/issues" "${args[@]}" --jq .html_url)"
    echo "opened: $url"
  fi
done
