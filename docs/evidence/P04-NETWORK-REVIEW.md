# P04 — Network and operations design review

- The P03 design commit `230839340e706649b17d55db182a4af913a2373c`, source tag
  and manifest digest were checked before drafting dependent contracts.
  The Classic, historical archive and workflow trees are outside this
  documentation diff.
- Relative links, catalog IDs, contract sections, invariant ID scopes
  and Markdown whitespace were checked locally. The review found 120
  resolved local links, 17 complete templates, 111 unique invariant IDs
  and 28 acyclic catalog entries. The staged `git diff --check` covers
  this phase's documents.
- The interface review traced generation, region epoch, catalog identity
  and authority from handshake to session binding, command consumption,
  snapshot assembly, client reconciliation and operation logging.
  Failure paths cover stale control, incomplete views, queue saturation,
  disconnect and durable operation outcome.
- The limit review checked cross-contract accounting. The 128 proposed
  maximum rows at 64 encoded bytes use 8 KiB before metadata. The 9 KiB
  complete frame ceiling leaves room for required view metadata and the
  fixed envelope. Nominal healthy cadence gives 90 KiB/s of bounded
  snapshot application bytes per connection before protocol overhead.
  These are arithmetic checks against proposals, not measurements.
- P04 validation is design-only. No runtime, browser, database,
  deployment or load tests were executed. [Performance budgets](../PERFORMANCE-BUDGET.md)
  identify later evidence requirements and the P12 local run ceiling.

See [P04](../phases/P04-REPORT.md) and the [contract index](../contracts/INDEX.md).
