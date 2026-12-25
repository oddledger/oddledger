title: corpus: build archived-entry-restored as a synthetic case
labels: complexity: high, type: corpus

## Summary

The archival case is planned but has no data. It needs ledgers that create a
persistent contract entry, let it expire and be archived, then restore it.

## Acceptance Criteria

- [ ] `oddledger-gen` builds the ledgers for create, archive and restore of one persistent entry.
- [ ] The normalized output shows the same value before archival and after the restore, and the restore recorded as a restore (`Restored` in the meta), not a new entry. Extend `docs/normalized-format.md` if a new field is needed.
- [ ] Hand-written tests in `crates/oddledger-gen/tests/cases.rs`.
- [ ] Status `captured`, and `oddledger validate --strict` passes.

## Tech Stack

Rust, stellar-xdr (ContractData, TTL and LedgerEntryChange::Restored).
