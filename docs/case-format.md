# Case format

Each case is a directory under `corpus/cases/`, named after the case id.

```
corpus/cases/fee-bump-payment/
├── case.toml       what the case is and what an indexer must get right
├── ledger.xdr      the ledger data, once captured
└── expected.json   the normalized output a correct indexer produces, once verified
```

## case.toml

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | yes | Kebab-case id. Must equal the directory name. |
| `title` | yes | One line, 100 characters or fewer. |
| `caps` | yes | CAPs that introduced the pattern, written `CAP-15` or `CAP-46-12`. |
| `min_protocol` | yes | First protocol version on which the case can occur. |
| `network` | yes | `pubnet`, `testnet`, `quickstart` or `synthetic`. |
| `status` | yes | `planned`, `captured` or `verified`. |
| `tags` | no | Free-form tags such as `soroban` or `fee-bump`. |
| `ledgers` | no | Ledger sequence numbers the data came from. Required once captured, unless `network = "synthetic"`. |
| `description` | yes | Why the case is rare and how indexers get it wrong. |
| `must` | yes | What a correct indexer records. One check per line. |

Unknown fields are rejected, so a typo fails loudly.

## Status and the files it requires

| Status | `ledger.xdr` | `expected.json` |
| --- | --- | --- |
| `planned` | not yet | not yet |
| `captured` | required | optional |
| `verified` | required | required, reviewed by a second person |

## ledger.xdr

One base64-encoded `LedgerCloseMeta` per line. Blank lines are ignored. The
validator decodes every line with depth and length limits, so a truncated or
oversized file fails validation instead of hanging.

## expected.json

A JSON object in the normalized shape described in
[normalized-format.md](normalized-format.md). `oddledger decode <case>`
prints that shape from the case's ledgers.

## Checking your case

```sh
cargo run -p oddledger -- validate --strict
cargo run -p oddledger -- coverage
cargo run -p oddledger -- decode <case-id>
```
