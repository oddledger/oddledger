title: feat(cli): add --json output to oddledger coverage
labels: complexity: trivial, type: feature, good first issue

## Summary

`oddledger coverage` prints a Markdown table. Badges, dashboards and other
tools need the same numbers as JSON.

## Acceptance Criteria

- [ ] `oddledger coverage --json` prints a JSON array with one object per CAP: `cap`, `verified`, `captured`, `planned`, `cases`.
- [ ] CAPs appear in the same order as in the Markdown table.
- [ ] Without `--json` the output is unchanged.
- [ ] A test in `crates/oddledger-cli/tests` checks the JSON shape.

## Tech Stack

Rust, clap, serde_json. Code lives in `crates/oddledger-cli/src/main.rs` and `crates/oddledger-corpus/src/coverage.rs`.
