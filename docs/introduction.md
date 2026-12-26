# Oddledger

Oddledger is a shared test kit of rare but valid Stellar ledgers, for anyone
who reads the ledger: indexers, explorers, wallets and SDKs.

Most indexers handle ordinary payments well and then break, quietly, on the
odd cases: a fee-bump transaction, a muxed account, a path payment that fills
against an offer and a liquidity pool, a claimable balance created under a
sponsor. Oddledger collects those cases, tags each with the CAP that
introduced it, and states what a correct indexer records.

## What's in it

- **A corpus of cases.** Each is a directory with a manifest of what to check,
  the ledger data, and the expected output. See [Case format](case-format.md).
- **A decoder.** `oddledger decode` turns a case's ledgers into the facts an
  indexer should record. See [Normalized output](normalized-format.md).
- **A replay harness.** `oddledger replay` runs your indexer against every
  case through a small adapter and lists what it got wrong. See
  [Writing an adapter](adapters.md).
- **SDK runners and a linter.** A JavaScript SDK runner checks the SDK
  against the corpus, and a Go lint rule catches one common ingestion
  mistake in code review.
- **Guides.** Short pages on each pattern, for indexer authors.

## Quick start

```sh
git clone https://github.com/oddledger/oddledger
cd oddledger
cargo run -p oddledger -- list
cargo run -p oddledger -- decode fee-bump-payment
cargo run -p oddledger -- replay --adapter "cargo run -q -p oddledger -- decode --stdin"
```
