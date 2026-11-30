# P05 — Gameplay, persistence, economy and expansion contracts

**Status** — Documentation implemented. Runtime, database, protocol
extensions and target evidence remain with their implementation phases.

## Entry and output

P03 and P04 were committed on `phase/origins-foundation` before P05.
The entry head was `b1c766a495754bb23a914be39393d3b247483bde`, with the
existing Classic preservation tag and local isolation evidence.

- C011–C013 specify integer mounted movement, one targeted PvE attack,
  deterministic lethal resolution, creature pursuit and return, respawn,
  and bounded disconnected combat retention. Initial tuning is proposed.
- [C015](../contracts/C015-persistence-and-migrations.md) defines the
  isolated PostgreSQL relations, write ownership, two revision domains
  and a checkpoint sampling target of roughly five seconds when writes
  succeed. [C016](../contracts/C016-inventory-and-economy.md) defines the
  stable defeat identity, exact request comparison and atomic effect
  plus receipt. A lost response can recover a committed receipt under
  the same event identity. A lost volatile event is not fabricated.
- C017–C018 define reserved and fenced local transfer, terminal commit
  or abort, restart of the same durable character and isolated restore
  boundaries. A timeout alone cannot reactivate the source after
  dispatch. A durable abort advances the old expected revision and
  records the terminal failure so delayed original work cannot move
  the character afterward.
- C019–C021 and C028 are authored drafts for later social, event,
  competitive and privacy/monetization work. The preview remains scoped
  to mounted PvE. No competitive entitlement or checkout is part of
  this foundation.
- [ADR-0009](../decisions/ADR-0009-origins-persistence.md),
  [ADR-0010](../decisions/ADR-0010-local-region-handoff.md), and
  [ADR-0011](../decisions/ADR-0011-future-distributed-authority.md) record
  the isolation, local handoff decision and future fencing prerequisites.
  Distributed authority remains an unevidenced later topology.
- The [contract index](../contracts/INDEX.md) links all 28 domains and
  prerequisites. The [roadmap](../ROADMAP.md) links the eight execution
  specs P06–P13, their checks, fixtures, deliverable order and exit gates.

## Validation and next gate

Reviewed the contract templates, local links, enumerated phase and
invariant IDs, prerequisite ordering, and the relationships among combat,
scope, revisions, typed receipts and wire extensions. Ran
`git diff --check`. [P05 evidence](../evidence/P05-CONTRACT-REVIEW.md)
records the documentary scope and observed checks.

The authored catalog is complete. P06 is ready for the owner's next
instruction. Its workspace, versioned content fixtures, core and codec
checks are future work. PostgreSQL is required to verify the P07/P09/P10
requirements. Provisioning, wire extensions, desktop presentation
evidence and later load remain with their named phases.
