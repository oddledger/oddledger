# Changelog

All notable changes to Oddledger are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Fixed

- `oddledger replay` could hang forever when an adapter printed a lot of
  output before reading all of its input. Ledgers are now written to the
  adapter on their own thread.
- `oddledger replay` exited 0 when it compared no cases at all, such as
  `--case` naming a planned case or an empty cases directory, so a CI job
  could pass without checking anything. It now exits 2 with an error.

### Added

- `oddledger replay --timeout <seconds>` (default 120): an adapter still
  running after that is stopped, with every process it started, and
  reported as an adapter failure.

## [0.1.0] - 2026-12-28

First release.

### Corpus

- Case format: a directory per case with `case.toml`, `ledger.xdr` and
  `expected.json`, and three statuses (planned, captured, verified).
- Seven cases. Four have ledger data and expected output: fee bump, muxed
  accounts, a claimable balance created under a sponsor, and a path payment
  that fills against an order book offer and a liquidity pool. Archival and
  restore, Soroban events and protocol 23 transfer events are planned.

### Tools

- `oddledger list`, `validate`, `coverage` (per CAP), `decode` and `replay`.
- `oddledger-corpus` library: loading, validation with bounded XDR decoding,
  coverage, the normalized ledger view (format 2) and the replay harness.
- `oddledger-gen`: builds synthetic ledgers from XDR types, hashed with a
  passphrase no real network uses.
- Replay harness with a stdin/stdout adapter protocol, a reference adapter
  (`oddledger decode --stdin`), a deliberately naive adapter for demos, and
  a `--partial` mode for adapters that fill only some fields.
- JavaScript SDK runner (`runners/js`), checked against every captured case
  in CI.
- Go linter (`lint/go`) with one rule: participants taken from the envelope.

### Docs

- Case format, normalized output, writing an adapter, architecture and
  roadmap; guide pages on muxed accounts and participants; an mdBook docs
  site built in CI.

[0.1.0]: https://github.com/oddledger/oddledger/releases/tag/v0.1.0
