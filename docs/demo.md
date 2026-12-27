# Demo

`scripts/demo.sh` walks through Oddledger in seven steps, pausing for Enter
between them, which suits a screen recording of about two minutes.

```sh
cargo build
(cd runners/js && npm install)
scripts/demo.sh
```

1. `oddledger list`: the cases, each tagged with the CAP that introduced it.
2. `oddledger coverage`: which CAPs the corpus covers.
3. `oddledger decode fee-bump-payment`: what a correct indexer records.
4. `oddledger replay` with the reference adapter: every case matches.
5. `oddledger replay` with the naive adapter: replay catches its mistakes.
6. `oddledger replay --partial` with the JavaScript SDK runner.
7. `oddledger-lint` on a file that takes participants from the envelope.

Set `DEMO_FAST=1` to run it without pauses.
