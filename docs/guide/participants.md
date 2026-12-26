# Participants

**Cases:** [`fee-bump-payment`](../../corpus/cases/fee-bump-payment), [`sponsored-claimable-balance`](../../corpus/cases/sponsored-claimable-balance), [`path-payment-through-pool`](../../corpus/cases/path-payment-through-pool) · **Lint rule:** [participants](../../lint/go)

"Which accounts did this transaction touch?" drives account pages, search
and notifications. The quick answer reads the envelope: the source account
and every destination. That answer is wrong in both directions.

## Why the envelope is the wrong source

The envelope says what the transaction asked for. The meta says what the
ledger changed. They differ in common cases:

| Case | Envelope misses | Envelope adds |
| --- | --- | --- |
| Fee bump | The fee source, whose balance pays the fee | |
| Sponsorship | The sponsor, whose account now carries a reserve | |
| Path payment | Every offer owner the payment filled against | |
| Claimable balance | | Claimants, whose accounts don't change until they claim |
| Failed transaction | | Destinations that received nothing |

## What to record

A participant is an account whose account entry or trustline entry the
transaction created, updated, removed or restored, including during fee
processing. Read them from the `Created`, `Updated`, `Removed` and
`Restored` changes in the transaction's fee processing and apply meta. A
`State` change on its own is a value before a change, so skip it.

On `fee-bump-payment` the difference is easy to see. The naive answer from
the envelope is the inner source and the destination. The meta adds the fee
source, which the envelope only names in the fee-bump wrapper:

```
oddledger replay --case fee-bump-payment --adapter oddledger-naive-adapter

DIFF  fee-bump-payment: 4 difference(s)
      ledgers[0].transactions[0].participants[0]: expected "GCQ2DINB…", got "GCZLFMVS…"
```

## Catch it in code review

The Go lint rule flags participant lists built from an envelope:

```sh
cd lint/go && go run ./cmd/oddledger-lint /path/to/your/indexer/...
```
