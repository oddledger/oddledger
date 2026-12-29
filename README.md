# Oddledger

[![CI](https://github.com/oddledger/oddledger/actions/workflows/ci.yml/badge.svg)](https://github.com/oddledger/oddledger/actions/workflows/ci.yml) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE) ![Network: Stellar](https://img.shields.io/badge/network-Stellar-black)

**A shared test kit of rare but valid Stellar ledgers, for anyone who reads the ledger: indexers, explorers, wallets and SDKs.**

Most Stellar indexers work on ordinary payments and then break, quietly, on the
odd cases: a fee-bump transaction, a muxed account, a path payment that fills
against three offers and a liquidity pool, a contract entry that was archived
and then restored. Each team finds these one production incident at a time.

Oddledger collects those cases in one place, tags each one with the CAP that
introduced it, and states what a correct indexer has to record. Run your
indexer against the corpus and you find the gaps before mainnet does.

> **Status: early.** The case format, validator, coverage report, decoder,
> case generator and replay harness work. Four of the seven cases have ledger
> data so far. A JavaScript SDK runner and a first Go lint rule are in.
> See the [roadmap](docs/roadmap.md).

## What's in it

| Part | What it does | State |
| --- | --- | --- |
| [Corpus](corpus/cases) | Rare ledger cases, each with a manifest of what to check | 4 captured, 3 planned |
| [`oddledger-corpus`](crates/oddledger-corpus) | Loads and validates cases, reports coverage per CAP | Working |
| [`oddledger` CLI](crates/oddledger-cli) | `list`, `validate`, `coverage`, `decode`, `replay` | Working |
| [`oddledger-gen`](crates/oddledger-gen) | Builds synthetic ledgers for cases no network produces on demand | Working |
| Replay harness | `oddledger replay` runs an indexer against every case through an [adapter](docs/adapters.md) and lists the differences | Working |
| [SDK conformance runners](runners) | Decode each case with another SDK and compare; [JavaScript](runners/js) so far | Working |
| [Linter](lint/go) | Flags ingestion mistakes in Go indexer code; first rule: participants from the envelope | Working |
| [Hardening guide](docs/guide) | Short pages on each pattern for indexer authors: muxed accounts and participants so far | Started |
| Docs site | The `docs` folder as an [mdBook](https://rust-lang.github.io/mdBook/), published at [oddledger.github.io/oddledger](https://oddledger.github.io/oddledger/) | Working |

How the parts fit together is in [docs/architecture.md](docs/architecture.md).

## Getting started

You need Rust 1.87 or newer.

```sh
git clone https://github.com/oddledger/oddledger
cd oddledger
cargo run -p oddledger -- list
cargo run -p oddledger -- validate
cargo run -p oddledger -- coverage
cargo run -p oddledger -- decode fee-bump-payment
cargo run -p oddledger -- replay --adapter "cargo run -q -p oddledger -- decode --stdin"
```

`decode` prints what a correct indexer records for a case, in the shape
described in [docs/normalized-format.md](docs/normalized-format.md).

`coverage` prints a Markdown table of how many cases cover each CAP:

```
| CAP | Verified | Captured | Planned | Cases |
| --- | ---: | ---: | ---: | --- |
| CAP-15 | 0 | 1 | 0 | fee-bump-payment |
| CAP-23 | 0 | 0 | 1 | sponsored-claimable-balance |
...
```

## A case

Each case is a directory with a `case.toml`:

```toml
id = "fee-bump-payment"
title = "Fee-bump transaction wrapping a plain payment"
caps = ["CAP-15"]
min_protocol = 13
network = "testnet"
status = "planned"
tags = ["classic", "fee-bump"]
description = "A fee-bump envelope carries an inner transaction ..."
must = [
  "record both the outer (fee-bump) hash and the inner transaction hash",
  "charge the fee to the fee source, not the inner source account",
]
```

Once captured it gains `ledger.xdr` (base64 `LedgerCloseMeta`, one per line),
and once verified `expected.json`. The full format is in
[docs/case-format.md](docs/case-format.md).

## Scope

In scope: ledger patterns that are valid on some network but rare enough that
indexers mishandle them; tools to replay them, compare SDKs and lint ingestion
code; short guides for indexer authors.

Out of scope: running an indexer or a hosted API, invalid or malformed XDR
fuzzing (a separate project), and performance benchmarks.

## Maintainers

| Name | GitHub | Role |
| --- | --- | --- |
| Fayokunmi | [@Fayyo](https://github.com/Fayyo) | Maintainer |

Questions about an issue go in the issue itself; mention @Fayyo if you're
stuck.

## Contributing

Contributions are welcome, and the easiest start is a new case. Read
[CONTRIBUTING.md](CONTRIBUTING.md), then look for issues labelled
`good first issue`. Security problems go through [SECURITY.md](SECURITY.md).

## Licence

Apache-2.0. See [LICENSE](LICENSE).
