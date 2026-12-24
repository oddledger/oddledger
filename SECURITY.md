# Security policy

## Reporting a problem

Please report security problems privately through GitHub's
[private vulnerability reporting](https://github.com/oddledger/oddledger/security/advisories/new)
for this repository. Don't open a public issue for them.

Include what you found, how to reproduce it, and which version or commit you
used. We aim to reply within five working days.

## Scope

In scope:

- The `oddledger` CLI and the `oddledger-corpus` library, for example a
  `ledger.xdr` file that makes the validator hang, crash or use unbounded
  memory despite the decode limits.
- Anything in the corpus that is not what its manifest says it is.

Out of scope:

- Problems in the Stellar network, stellar-core, or the SDKs themselves.
  Report those to the [Stellar Development Foundation](https://stellar.org/grants-and-funding/bug-bounty).
- Indexers that Oddledger finds bugs in. Tell their maintainers; Oddledger
  exists to help with exactly that.

## Status

Oddledger is early, unreleased software and has not been audited. It reads
ledger data and writes reports; it never holds keys or signs transactions.
