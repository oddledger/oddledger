title: feat(cli): filter oddledger list by tag and status
labels: complexity: trivial, type: feature, good first issue

## Summary

With more cases, `oddledger list` needs filters so contributors can find,
for example, every planned Soroban case.

## Acceptance Criteria

- [ ] `--tag <tag>` keeps cases that carry the tag.
- [ ] `--status planned|captured|verified` keeps cases with that status.
- [ ] Both flags can be combined, and work with `--json`.
- [ ] An unknown status is an error with a clear message.
- [ ] Tests cover each filter.

## Tech Stack

Rust, clap. `crates/oddledger-cli/src/main.rs`.
