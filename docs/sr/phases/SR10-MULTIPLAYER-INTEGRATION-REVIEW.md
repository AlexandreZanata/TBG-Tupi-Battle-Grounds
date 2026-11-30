# SR10 — Multiplayer integration review

**State** — Planned; the five-layer separation is documented in the SR roadmap.

## Dependencies

SR04–SR08, P12.

## Owning module

P08/P12 (AOI, replication, load); contracts C003, C004, C006–C009, C015, C017, C024. SR phases refine these owners; they do not duplicate them.

## Objective

Confirm that presentation layers never change authority, replication or capacity rules.

## Affected files

Review only; findings go to the owning phase.

## Work order

1. Keep five layers separate: server gameplay relevance (AOI 32 m cells, 48/56 m enter/exit), network replication (full AOI snapshot at 10 Hz, ≤128 rows), client visibility, graphic LOD, animation rate.
2. Check that camera distance (≤20 m) and haze (≤125 m) stay inside the AOI so nothing visible is unreplicated and nothing hidden can affect the player unseen.
3. Map the forest kit and the raptor to gameplay definitions through registry bindings only.
4. Prepare P12 bot scenarios: distributed, concentrated, simultaneous movement and attacks, AOI churn, reconnection, region transfer, slow clients, queue saturation, persistence failure.

## Tests and scoped verification

P12 scenarios run only under P12 authorization; no production load. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

No tick, message-size, queue or combat value changed for presentation.

## Evidence

Review record.
