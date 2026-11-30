# ADR-0007 — Region-local area of interest and complete snapshots

**Status** — Accepted for P04. Initial tuning remains proposed.

Choose a server-owned spatial grid per region and project a complete public
area of interest (AOI) for each authenticated recipient. Update grid membership
with simulation changes. Use distinct enter and exit radii to reduce boundary
churn. Add effective gameplay threats to geometric membership and publish a
canonically ordered, complete set from a committed tick. A reliable
region-begin barrier establishes the view epoch. Absence in a newer complete
view removes the handle.

A region-wide broadcast would process and transmit every public entity for
every recipient even when travel separates their interests. An acknowledged
delta protocol would reduce some transmitted bytes but introduce baseline
retention and a new loss/recovery path across congestion and reconnect. The
limited grid and complete view keep the Technical Preview replication and
resynchronization rules observable.

A crowd concentrated in one cell can still make every live region entity
relevant. Set region admission below the representable snapshot ceiling and
reserve capacity before activation or transfer. When capacity runs out,
delay optional spawns or reject admission. Preserve effective attacker
visibility and the complete-replacement semantics. The first snapshot
profile and proposed limits are canonical in [C006](../contracts/C006-aoi-and-replication.md).
The [wire contract](../contracts/C007-wire-protocol.md) owns encoded
bounds and barriers, and [C024](../contracts/C024-observability-and-capacity.md)
owns capacity evidence.

Revisit cadence, grid size and visibility sizes after P12 measures
distributed and concentrated play. A future delta profile needs a compatible
envelope, acknowledgement and resync rules, and repeatable evidence that it
preserves the effective public view.
