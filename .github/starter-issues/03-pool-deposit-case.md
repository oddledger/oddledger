title: corpus: propose a planned case for a liquidity pool deposit and withdrawal
labels: complexity: trivial, type: corpus, good first issue

## Summary

Liquidity pool deposits and withdrawals (CAP-38) change pool shares and
reserves in ways indexers often get wrong. The corpus has no case for them yet.

## Acceptance Criteria

- [ ] New `corpus/cases/pool-deposit-withdraw/case.toml` with `status = "planned"`, following `docs/case-format.md`.
- [ ] `caps = ["CAP-38"]` and the right `min_protocol`.
- [ ] `must` lists at least three specific checks, such as pool shares minted, reserves taken and the price bounds used.
- [ ] `cargo run -p oddledger -- validate --strict` passes.

## Tech Stack

TOML only. Read `docs/case-format.md` and a captured case such as `path-payment-through-pool` first.
