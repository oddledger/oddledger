# Muxed accounts

**Case:** [`muxed-account-payment`](../../corpus/cases/muxed-account-payment) · **CAP:** [CAP-27](https://github.com/stellar/stellar-protocol/blob/master/core/cap-0027.md)

A muxed account is an ordinary G... account plus a 64-bit id, written as an
M... address. Exchanges and custodians use the id to tell their customers
apart inside one account. The ledger has no separate entry for an M...
address: balances, sequence numbers and trustlines all belong to the G...
account underneath.

## What goes wrong

- **A second account appears.** The indexer stores the M... address as if it
  were an account, so one account's history is split in two and its balance
  looks wrong in both halves.
- **The id is lost.** The indexer strips the M... address down to its G...
  account and drops the id, so the custodian can no longer tell which
  customer a payment was for.
- **Only the transaction source is checked.** Muxed addresses can appear in
  the transaction source, the fee-bump fee source, each operation's own
  source, and destinations. An indexer that handles one place often misses
  the others.

## What to record

For every account field that can hold a muxed address, store two values: the
G... account and the mux id, which is empty for a plain G... address.

In the case's expected output, the transaction source is muxed with id 7,
the first payment goes to a muxed destination with id 42, and the second
payment has its own muxed source with id 9 and a plain destination:

```json
{
  "source": "GCZLFMVS…",
  "source_mux_id": 7,
  "operations": [
    { "source": "GCZLFMVS…", "source_mux_id": 7, "destination": "GDB4HQ6D…", "destination_mux_id": 42 },
    { "source": "GCZLFMVS…", "source_mux_id": 9, "destination": "GDB4HQ6D…", "destination_mux_id": null }
  ],
  "participants": ["GCZLFMVS…", "GDB4HQ6D…"]
}
```

Participants are G... accounts only. They come from the meta, which never
mentions mux ids.

## Check your indexer

```sh
cargo run -p oddledger -- replay --case muxed-account-payment --adapter "<your adapter>"
```
