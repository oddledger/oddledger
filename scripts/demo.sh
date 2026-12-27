#!/usr/bin/env bash
# A two-minute walkthrough of Oddledger, for a screen recording.
#
#   scripts/demo.sh            # pauses for Enter between steps
#   DEMO_FAST=1 scripts/demo.sh
#
# Run from the repository root after `cargo build` and, for the last step,
# `npm install` in runners/js.
set -euo pipefail

BIN="cargo run -q -p oddledger --"
NAIVE="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/debug/oddledger-naive-adapter"
cargo build -q

step() {
  printf '\n\033[1m%s\033[0m\n' "$1"
  printf '\033[2m$ %s\033[0m\n' "$2"
  if [ -z "${DEMO_FAST:-}" ]; then read -r -p "" _; fi
  eval "$2" || true
}

step "1. The corpus: rare but valid ledger cases, each tagged with the CAP that introduced it." \
  "$BIN list"

step "2. Which CAPs the corpus covers so far." \
  "$BIN coverage"

step "3. What a correct indexer records for a fee bump: two hashes, and the fee paid by someone other than the sender." \
  "$BIN decode fee-bump-payment | head -40"

step "4. A correct indexer passes every case. Here Oddledger's own decoder plays the indexer." \
  "$BIN replay --adapter '$BIN decode --stdin'"

step "5. A naive indexer takes participants from the envelope and forgets inner hashes. Replay catches it." \
  "$BIN replay --adapter '$NAIVE'"

step "6. The same corpus checks SDKs: the Stellar JavaScript SDK against the Rust decoder." \
  "[ -d runners/js/node_modules ] && $BIN replay --partial --adapter 'node runners/js/adapter.js' || echo '(run npm install in runners/js first)'"

step "7. And the linter catches the participants mistake in code review." \
  "(cd lint/go && go run ./cmd/oddledger-lint participants/testdata/pos_append_source.go.txt)"
