# JavaScript conformance runner

Decodes every captured Oddledger case with the Stellar JavaScript SDK
(`@stellar/stellar-base`) and prints the normalized view, so `oddledger
replay` can show where the JavaScript SDK and the Rust XDR library disagree.

## Running it

```sh
cd runners/js && npm install && cd ../..
cargo run -p oddledger -- replay --partial --adapter "node runners/js/adapter.js"
```

`--partial` is needed because the runner fills only some fields.

## Fields it fills

- Ledger: `sequence`, `protocol`, `close_time`.
- Transaction: `hash`, `inner_hash`, `fee_source`, `fee_source_mux_id`,
  `source`, `source_mux_id`, `fee_charged`, `successful`, `result`,
  `inner_result`.
- Operation: `index`, `type`, `source`, `source_mux_id`, and for payments,
  path payments, create account and account merge, `destination` and
  `destination_mux_id`.

Hashes are computed by the SDK from the envelope and the passphrase, and
checked against the hash in the ledger's result.

## Not yet filled

Operation `result`, `amount_received`, `trades`, `balance_id`, `claimants`
and `sponsored`; transaction `events` and `participants`. Each of these is a
good first contribution.
