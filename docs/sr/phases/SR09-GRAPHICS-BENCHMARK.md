# SR09 — Graphics benchmark

**State** — Planned; the existing Asset Lab measures FPS, triangles and joints.

## Dependencies

SR02. Uses the AF09 Asset Lab.

## Owning module

AF09 Asset Lab (`asset_lab/`), C022 budgets. SR phases refine these owners; they do not duplicate them.

## Objective

Reproducible graphics scenarios with 1 to 500 synthetic raptors, idle, walking, attacking, concentrated and spread.

## Affected files

`asset_lab/subject.rs` (scenarios 1/10/50/100/200/500 exist), `asset_lab/capture.rs` report.

## Work order

1. Add 25 to the scenario list and spread/concentrated layouts.
2. Report frame time p50/p95/p99, entities, triangles, skinned meshes, draw submissions where available, memory and asset load time.
3. Run only small authorized scenarios (1, 10, 25, 50) by default; >50 needs `--allow-large-scenario` and owner authorization.
4. Label every number as observed or estimated; synthetic raptors are not players.

## Tests and scoped verification

Scripted Asset Lab runs with `--capture` and `--report`. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

A table per scenario and target; no capacity claim for the server or network.

## Evidence

`docs/sr/evidence/SR09-BENCHMARK.md`.
