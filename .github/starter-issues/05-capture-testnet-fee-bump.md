title: corpus: capture fee-bump-payment from a real testnet ledger
labels: complexity: medium, type: corpus

## Summary

`fee-bump-payment` is built in code today. A real testnet ledger makes it
stronger, because it carries real signatures and real fee processing.

## Acceptance Criteria

- [ ] Submit or find a fee-bump payment on testnet and fetch its ledger with Stellar RPC `getLedgers`.
- [ ] Add the ledger as a second case, `fee-bump-payment-testnet`, with `network = "testnet"` and the sequence in `ledgers`, so the synthetic case stays.
- [ ] Write `expected.json` with `oddledger decode` and check each field against the ledger by hand.
- [ ] `oddledger replay --adapter "oddledger decode --stdin"` passes.
- [ ] The pull request says how the ledger was found or made.

## Tech Stack

Stellar RPC, the Stellar CLI or any SDK to submit the transaction, Rust for the case tooling.
