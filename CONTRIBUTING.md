# Contributing to Oddledger

Thanks for helping. Most contributions are one of three kinds: a new case,
code for the CLI or harness, or a guide page.

## Before you start

1. Comment on the issue you want so it can be assigned to you. One person per
   issue keeps work from overlapping.
2. If there's no issue yet, open one first, using the "Propose a ledger case"
   template for a new case.

## Setting up

```sh
cargo test --all
cargo run -p oddledger -- validate --strict
```

Both must pass before you open a pull request. CI runs the same commands plus
`cargo fmt --check` and `cargo clippy -- -D warnings`.

## Adding a case

1. Create `corpus/cases/<id>/case.toml` following
   [docs/case-format.md](docs/case-format.md). Start at `status = "planned"`.
2. Fill `must` with what a correct indexer records, one check per line. Be
   specific: "record the inner transaction hash", not "handle fee bumps".
3. When you have ledger data, add `ledger.xdr`, list the ledger sequence
   numbers in `ledgers`, and move the status to `captured`.
4. Run `validate --strict`.

A case moves to `verified` only after a second contributor reviews
`expected.json` against the ledger.

## Pull requests

The `main` branch is protected. Every change reaches it through a pull
request that:

- passes all four CI checks (`rust`, `js-runner`, `go-lint`, `docs`);
- is up to date with `main`;
- has an approving review from the maintainer, who owns every file
  (see `.github/CODEOWNERS`), given after your last push;
- has every review conversation resolved.

Force pushes to `main` and deleting it are blocked.

- Keep each pull request to one issue.
- Explain in the description what changed and how you checked it.
- New code comes with tests.

## Conduct

Be kind and assume good faith. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
