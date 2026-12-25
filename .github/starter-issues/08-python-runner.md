title: feat(runners): Python conformance runner with py-stellar-base
labels: complexity: high, type: feature

## Summary

The corpus doubles as a conformance suite for Stellar SDKs. A Python runner
shows where `stellar_sdk` decodes a case differently from the Rust XDR
library.

## Acceptance Criteria

- [ ] `runners/python` reads a case's `ledger.xdr`, decodes it with `stellar_sdk`, and prints the normalized JSON for at least hashes, sources, fee sources, mux ids and operation types.
- [ ] It works as a replay adapter: `oddledger replay --adapter "python runners/python/adapter.py"`.
- [ ] Any field it can't produce yet is listed in its README.
- [ ] CI runs it on every captured case.

## Tech Stack

Python 3.11+, stellar-sdk (py-stellar-base), GitHub Actions.
