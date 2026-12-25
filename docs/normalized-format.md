# Normalized output

`oddledger decode <case>` prints, and every `expected.json` holds, the same
JSON shape: the facts a correct indexer records about a ledger. The format
has a version number in `format`; it changes only with a new number. Format 2 added the path payment, claimable balance and sponsorship fields.

```json
{
  "format": 2,
  "ledgers": [
    {
      "sequence": 1000,
      "protocol": 23,
      "close_time": 1796088200,
      "transactions": [ ... ]
    }
  ]
}
```

## Transaction

| Field | Meaning |
| --- | --- |
| `hash` | Hash the network knows the transaction by. For a fee bump, the outer hash. Recomputed from the envelope and the network passphrase. |
| `inner_hash` | Inner transaction hash for a fee bump, otherwise `null`. |
| `fee_source`, `fee_source_mux_id` | Account that paid the fee, as a G... address, and its mux id if the envelope used an M... address. |
| `source`, `source_mux_id` | Source of the transaction, or of the inner transaction for a fee bump. |
| `fee_charged` | Stroops charged, from the transaction result. |
| `successful` | Whether the transaction, or the inner transaction, succeeded. |
| `result`, `inner_result` | Result codes, such as `TxFeeBumpInnerSuccess` and `TxSuccess`. |
| `operations` | One entry per operation, below. |
| `events` | Contract and system events in emission order. Diagnostic events are left out. |
| `participants` | G... addresses whose account or trustline entries the transaction changed, fee processing included, sorted. |

Participants come from the meta on purpose. The envelope names accounts that
may not change (a payment to yourself) and leaves out accounts that do (a fee
source, a sponsor, a path payment's counterparties).

## Operation

| Field | Meaning |
| --- | --- |
| `index` | Position in the transaction, from 0. |
| `type` | Operation type, such as `Payment`. |
| `source`, `source_mux_id` | The operation's own source, or the transaction's. |
| `destination`, `destination_mux_id` | For payments, path payments, create account and account merge. |
| `result` | Operation type plus result code, such as `PaymentSuccess`, or an outer code such as `OpNoAccount`. `null` when the transaction failed before its operations ran. |
| `amount_received` | Successful path payments only: what the destination actually received, from the result. |
| `trades` | Successful path payments only: one entry per fill, below. |
| `balance_id` | Successful create-claimable-balance only: the new balance's id, which appears only in the result. |
| `claimants` | Create-claimable-balance only: each claimant's G... address, in envelope order. |
| `sponsored` | Entries the operation created whose reserve another account pays, from the meta: `entry` (such as `ClaimableBalance`) and `sponsor`. |

The last five fields are left out of the JSON when they don't apply.

## Trade

| Field | Meaning |
| --- | --- |
| `kind` | `order_book` or `liquidity_pool`. |
| `seller`, `offer_id` | Offer owner and offer id, for an order book fill. |
| `pool` | Pool id, for a liquidity pool fill. |
| `asset_sold`, `amount_sold` | What the offer owner or pool gave, as `native` or `CODE:ISSUER`. |
| `asset_bought`, `amount_bought` | What it took in return. |

## Event

| Field | Meaning |
| --- | --- |
| `operation` | Operation index, or `null` for a transaction-level event. |
| `stage` | For a transaction-level event, its stage, such as `BeforeAllTxs`. |
| `contract` | Contract address, if any. |
| `kind` | `Contract` or `System`. |
| `topics`, `data` | Base64 XDR `ScVal`s. |

## Synthetic cases

Cases with `network = "synthetic"` are built by `oddledger-gen` from XDR
types and hashed with the passphrase
`Oddledger Synthetic Network ; December 2026`, which no real network uses.
Their signatures are empty. Regenerate them with:

```sh
cargo run -p oddledger-gen
```
