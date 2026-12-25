title: feat(normalize): record trades for manage offer operations
labels: complexity: medium, type: feature

## Summary

Path payments already report one trade per fill. Manage buy and sell offer
operations also cross existing offers, and their results list the offers
claimed, but the normalized output drops them.

## Acceptance Criteria

- [ ] `trades` is filled for successful `ManageSellOffer`, `ManageBuyOffer` and `CreatePassiveSellOffer` operations, using the same `Trade` shape.
- [ ] A synthetic case in `oddledger-gen` where a sell offer crosses two existing offers, with hand-written tests like those in `crates/oddledger-gen/tests/cases.rs`.
- [ ] `docs/normalized-format.md` is updated, and `format` bumps to 3.

## Tech Stack

Rust, stellar-xdr. `crates/oddledger-corpus/src/normalize.rs`, `crates/oddledger-gen/src/lib.rs`.
