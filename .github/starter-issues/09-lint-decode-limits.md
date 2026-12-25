title: feat(lint): flag XDR decoding without depth and size limits
labels: complexity: high, type: feature

## Summary

Decoding ledger XDR without depth and length limits lets a malformed or
hostile ledger exhaust memory or the stack. Oddledger decodes with limits;
indexers should too.

## Acceptance Criteria

- [ ] A Go analyzer in `lint/go` (golang.org/x/tools/go/analysis) flags calls that decode XDR from untrusted input without a configured limit.
- [ ] At least three positive and three negative test files.
- [ ] `docs/guide/decode-limits.md` explains the rule and the fix.

## Tech Stack

Go, golang.org/x/tools/go/analysis, the Go Stellar SDK's xdr package.
