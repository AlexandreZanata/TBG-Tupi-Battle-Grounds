# P03 — Architecture and fundamental contracts

**Status** — Documentation implemented. Origins runtime and platform
verification remain pending.

## Entry and output

P02 finished on `phase/origins-foundation` at
`0292133b7381c9a7a563d2ab550267d66041efdb`. Its local Classic isolation gate
was met and its hosted and runtime checks remain deferred. Work in P03
was confined to Origins design and documentation.

- The root guidance, README, [roadmap](../ROADMAP.md) and phase status
  describe the real implementation order from P00 to P13.
- [Game design](../GAME-DESIGN.md) and [world design](../WORLD-DESIGN.md)
  specify the one-world capital/forest preview, mounted exploration and
  targeted PvE loop. Wider content and systems remain planned.
- [Architecture](../ARCHITECTURE.md) defines the five package boundaries,
  the regional owner model, fixed simulation, connection and asynchronous
  persistence. [ADR-0005](../decisions/ADR-0005-origins-stack.md) records
  exact proposed dependency pins and the reasons for direct WebSocket.
  Lightyear was evaluated through its upstream capabilities and compatibility
  declaration.
- The [index](../contracts/INDEX.md) names all 28 domains and the P03
  deliverables are C001–C005, C014, C022, C026 and C027. C027 preserves
  its original invariant IDs and Classic verification limits.
- [Development](../DEVELOPMENT.md), [asset pipeline](../ASSET-PIPELINE.md),
  [validation](../VALIDATION.md) and the reuse matrix record first
  implementation requirements, licensing and per-target evidence rules.

## Validation and next gate

`git diff --check` and local Markdown checks verified links, contract
structure, catalog count, phase table and the absence of runtime edits.
[Design review evidence](../evidence/P03-DESIGN-REVIEW.md) records the checks.
Toolchain availability and upstream manifest compatibility were inspected
without creating a lockfile or compiling. The pins still require P06–P08
resolution and runtime evidence. Linux, Windows and desktop web behavior
will be recorded separately through the applicable client phase.

P04 may now specify wire, sessions, AOI, backpressure, synchronization,
security, capacity and operational contracts against the P03 baseline.
The remaining gameplay and persistence contract specifications belong
to P05.
