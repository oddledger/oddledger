title: docs: hardening guide page for fee-bump transactions
labels: complexity: trivial, type: docs, good first issue

## Summary

Indexer authors need a short page on what to store for a fee bump, backed by
the `fee-bump-payment` case.

## Acceptance Criteria

- [ ] `docs/guide/fee-bump.md` explains the outer and inner hash, the fee source and the inner source, and what to store for each.
- [ ] Shows one wrong record and the right one, using values from `corpus/cases/fee-bump-payment/expected.json`.
- [ ] Links the case and CAP-15.
- [ ] Under 600 words.

## Tech Stack

Markdown. Run `cargo run -p oddledger -- decode fee-bump-payment` to see the expected record.
