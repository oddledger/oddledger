title: ci: keep a generated coverage page in docs/coverage.md
labels: complexity: medium, type: ci

## Summary

Reviewers and contributors should see per-CAP coverage without running the
tool.

## Acceptance Criteria

- [ ] `docs/coverage.md` holds the output of `oddledger coverage` with a one-line header.
- [ ] A CI step regenerates it and fails when the committed file is out of date, with a message that says which command to run.
- [ ] The README links the page.

## Tech Stack

GitHub Actions, shell, Rust CLI. `.github/workflows/ci.yml`.
