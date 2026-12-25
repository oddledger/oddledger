# Architecture

Oddledger has four parts. The corpus, its tooling, the generator and the replay harness are built so far.

```
          corpus/cases/*            (case.toml + ledger.xdr + expected.json)
                 │
                 ▼
        oddledger-corpus            load, validate, decode, report coverage  ← built
        oddledger-gen               build synthetic cases in code            ← built
                 │
     ┌───────────┼──────────────┐
     ▼           ▼              ▼
  harness     conformance     linter
  replay a    decode every    flag ingestion mistakes
  case into   case with the   in indexer source code
  an indexer  Go, JS and Rust
  through an  SDKs and report
  adapter,    where they
  diff its    disagree
  output
```

**Corpus.** Rare but valid ledgers, each tagged with the CAP that introduced
the pattern. Cases are captured from testnet or a local quickstart network,
or built in code from XDR types when no network can produce them on demand.

**Replay harness.** Feeds a case's ledgers to an indexer through an adapter
and compares what the indexer stored with `expected.json`. The adapter is a
small program that reads ledgers on stdin and writes normalized JSON on
stdout, so an indexer in any language can take part.

**Conformance runners.** Small runners for the Go, JavaScript and Rust Stellar
SDKs that decode each case and report where the SDKs disagree.

**Linter.** A static check for one language that flags three ingestion
mistakes: trusting unvalidated fields, decoding without depth and size caps,
and deriving participants from the envelope instead of the meta.

See the [roadmap](roadmap.md) for what lands when.
