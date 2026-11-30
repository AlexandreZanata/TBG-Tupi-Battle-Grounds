# ADR-0006 — Single region authority and simulation clock

**Status** — Accepted for P03.

Each region has one mutable simulation owner. The Technical Preview starts
with two regions inside one modular server process. The transport distributes
authenticated intentions to bounded queues, and the region owner validates
the current control generation again at consumption. Persistence performs
I/O outside the tick and returns typed results to that owner. Rendering
consumes state separately. [C003](../contracts/C003-identity-and-authority.md)
owns identity and fencing, [C004](../contracts/C004-simulation-and-time.md)
owns the clock and reproducible simulation scope, and [C005](../contracts/C005-regions-and-navigation.md)
owns the regional map semantics.

This choice keeps cross-region state ownership explicit enough to extend
to future processes. The local prototype does not establish distributed
authority, automatic failover or a recovery service level. C017 and C018
will specify ownership transfer and recovery before those implementations.
