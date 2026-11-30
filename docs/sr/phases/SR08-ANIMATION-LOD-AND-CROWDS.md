# SR08 — Animation LOD and crowds

**State** — Planned.

## Dependencies

SR07, SR09 measurements.

## Owning module

Client asset instances (`assets/instance.rs`). SR phases refine these owners; they do not duplicate them.

## Objective

Evaluate skeletal animation at lower rates for distant or off-screen entities without losing combat state.

## Affected files

`assets/instance.rs`, a planned animation-rate component.

## Work order

1. Profiles: local player at full rate; near 30–60 Hz; mid 15–30 Hz; far 5–15 Hz; off-camera suspended with state kept.
2. Confirm which mechanism Bevy 0.20.1 supports (player pause and manual advance, or per-entity update throttling).
3. Keep attack wind-ups and threats at full rate whatever the distance.
4. Never derive gameplay from animation evaluation.

## Tests and scoped verification

Unit test that a suspended instance resumes at the same clip time; Asset Lab timing at 50–200 raptors. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Measured animation time drops with no visible state loss when entities return to view.

## Evidence

Benchmark tables from SR09.
