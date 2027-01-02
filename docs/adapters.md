# Writing an adapter

`oddledger replay` checks an indexer by feeding it each captured case and
comparing what it reports with the case's `expected.json`. The indexer talks
to Oddledger through a small program called an adapter, which can be written
in any language.

## The protocol

1. Oddledger starts the adapter with `sh -c "<command>"`. The environment
   variable `ODDLEDGER_NETWORK_PASSPHRASE` holds the case's network
   passphrase, which the adapter needs to compute transaction hashes.
2. It writes the case's ledgers to the adapter's stdin, one base64
   `LedgerCloseMeta` per line, then closes stdin.
3. The adapter runs the ledgers through the indexer and prints one JSON
   document to stdout, in the shape described in
   [normalized-format.md](normalized-format.md).

A non-zero exit, output that isn't JSON, or running past the timeout counts
as an adapter failure. The timeout is 120 seconds per case by default; change
it with `--timeout <seconds>`. On timeout the adapter and every process it
started are stopped.

## Running it

```sh
cargo run -p oddledger -- replay --adapter "./my-adapter"
cargo run -p oddledger -- replay --adapter "./my-adapter" --case fee-bump-payment
```

Each case prints `ok`, `DIFF` with every differing field, or `FAIL`. This is the naive adapter below, with hashes and addresses shortened:

```
DIFF  fee-bump-payment: 4 difference(s)
      ledgers[0].transactions[0].inner_hash: expected "d98f7190…", got null
      ledgers[0].transactions[0].participants[0]: expected "GCQ2DINB…", got "GCZLFMVS…"
      ledgers[0].transactions[0].participants[1]: expected "GCZLFMVS…", got "GDB4HQ6D…"
      ledgers[0].transactions[0].participants[2]: expected "GDB4HQ6D…", got (missing)
ok    muxed-account-payment
1 matched, 1 differed, 0 adapter failures, 5 without ledger data
```

The exit code is 0 when every case matches, 1 when any case differs, and 2
when the adapter fails, a case can't be read, or no case had ledger data to
compare (for example `--case` naming a planned case).

### Partial adapters

An adapter that only produces some fields, such as an SDK runner or an
indexer that stores a subset, can run with `--partial`. Fields it leaves out
of an object are then not differences; fields it does produce must still
match, and array lengths still count.

```sh
cargo run -p oddledger -- replay --partial --adapter "node runners/js/adapter.js"
```

## Two adapters that ship with Oddledger

- **Reference:** `oddledger decode --stdin` decodes the ledgers with
  Oddledger's own normalizer. It matches every case by construction, and it's
  a starting point for an adapter that maps an indexer's tables to the
  normalized shape.
- **Naive:** `oddledger-naive-adapter` makes two mistakes on purpose: it takes
  participants from the envelope instead of the meta, and it drops the inner
  hash of fee bumps. Replay catches both on `fee-bump-payment`, and passes it
  on `muxed-account-payment`, which is a good reminder that one case is never
  enough.

## Mapping an indexer

Most indexers store rows in a database rather than printing JSON. A typical
adapter:

1. starts the indexer against a fresh database;
2. feeds it the ledgers from stdin, the same way it would read them from a
   ledger backend;
3. queries the stored transactions and operations and prints them in the
   normalized shape.

Fields the indexer doesn't store can be left out, and replay reports them as
missing, which is usually what you want to know.
