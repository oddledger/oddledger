# oddledger-lint (Go)

Static checks for Go indexer code, using only the Go standard library.

```sh
cd lint/go
go run ./cmd/oddledger-lint /path/to/your/indexer/...
```

It prints one line per finding and exits 1 when it finds something.

## Rules

| Rule | What it flags |
| --- | --- |
| participants | A participant list built from the transaction envelope instead of the meta. The envelope misses fee-bump payers, sponsors and the offer owners a path payment fills against. |

The check is syntactic: it follows names, not types. It fires on an append
to, or assignment of, anything named like `participants` whose value comes
from an `Envelope` field, a variable named `env` or `envelope`, or a local
variable read from one of those. Rename-proof checks need type information
and are a good contribution.

## Adding a rule

Each rule is a package with a `CheckFile` function and testdata files whose
first line says how many findings to expect (`// want: 2`). See
`participants/` for the pattern.
