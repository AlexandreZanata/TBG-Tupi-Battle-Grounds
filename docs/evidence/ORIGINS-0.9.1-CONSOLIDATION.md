# Origins 0.9.1 consolidation record (2026-12-05)

Integration branch `integrate/origins-0.9.1`, cut from `origin/main` 36917d48. It carries every open
pull request and the work fronts that were not already on `main`. This file records what was merged,
how the collisions between parallel stacks were resolved, what was validated, and what was left out.

## Merged

| Source | Content | Notes |
|---|---|---|
| #162 | Delta snapshots, ADR-0048, wire 1.21 | clean |
| #163 | Bounded arm search | clean |
| #165 (carries #164) | Creator polish, grooming and fur | clean |
| #168 (on #166) | Interaction targeting, three starter paths, claw slot, tenfold durability, Auto-Farm, ADR-0049, wire 1.22, migration 1013 | conflicts with #162 |
| #170 (on #169, #167) | ECO07 regional production, Grand Frontier Ranch, dinosaur commerce, ADR-0050 to ADR-0052, wire 1.23 and 1.24, migrations 1014 and 1015 | conflicts with #168 and #162 |
| `perf/origins-gpu-skin-cache` | PERF14 handoff documents only (stopped at its SC00 gate) | no code |

## Collisions and their resolution

- **Wire version.** Three stacks claimed 1.21 to 1.24. Order kept: 1.21 delta snapshots, 1.22 starter
  paths, 1.23 production, 1.24 ranch. `fixtures/v1_24.hex` carries the 1.22 inherited frames plus the
  delta sections of `v1_21.hex` with their version byte raised to 0x18; `v1_21.hex`, `v1_22.hex` and
  `v1_23.hex` stay as history. The wire contract tests read the 1.24 file.
- **Opcode 0x94.** The delta snapshot (ADR-0048) and the ranch stock board (ADR-0052) both used it.
  The delta snapshot keeps 0x94; the ranch stock board is now 0x95 and the ranch result 0x96
  (ADR-0052 and its wire notes updated). Client intent opcodes were already disjoint.
- **Migrations.** 1013 (weapon durability) then 1014 (regional production) then 1015 (dinosaur
  commerce); applied in order on a fresh PostgreSQL 19 fixture.
- **Content.** Catalog revision 21 (ADR-0049 is 18, ADR-0050 is 19, ADR-0051 is 20, this
  consolidation is 21). Backend manifest hashes and the embedded catalog were regenerated with
  `scripts/refresh-content-catalog.py`; recipes, the asset registry (revision 768, canonical form) and
  the audio provenance registry were merged by id.
- **Roster API.** The starter-line contract test now admits its dinosaurs through `RosterEntry`
  (ADR-0052) instead of the former tuple roster.
- **Stable cards.** The ADR-0052 individual cards replace the per-coat ADR-0049 cards. The role and
  speed labels of the first cards were dropped; the contract row says so.
- **Tests that were already stale on their own tips.** `adr0029` expected the capital bounds from
  before the ranch district (ADR-0051); the BE25 cutover test passed a `&str` where `MountLedger` is
  required (`tbg-world-server` now re-exports `MountLedger`); the integrity scenario wore the
  frontier weapon by 150 although ADR-0049 made it last 1500, and its wallet could not pay the repair.
  The `city_support` test harness now decodes through the stateful `ServerDecoder`, because deltas are
  not decodable frame by frame.

## Validation (work-front minimum plus consolidation checks, one tree, shared lock, 2 jobs)

| Check | Result |
|---|---|
| `cargo check` core, protocol, backend, server (lib and tests); client (lib and tests) | pass |
| `cargo test -p tbg-world-protocol` | pass (all wire contracts, delta and ranch) |
| `cargo test -p tbg-world-core --no-fail-fast` | pass |
| `cargo test -p tbg-world-backend` content, integrity and migration suites; `backend_migrations_pg` on the fixture | pass |
| `cargo test -p tbg-world-server --lib` | pass |
| Fixture suites `dino_commerce_pg`, `mount_artisan_pg`, `weaponsmith_pg`, `regional_production_pg`, `frontier_forge_pg`, `life_justice_pg`, `tupi_coins_pg` (`--ignored`) | pass |
| `resource_market_pg` | passed twice; failed once on its first inspect when it ran straight after another suite (timing, not reproduced) |
| `cargo test -p tbg-world-client --lib` | pass (277) |
| `tools/assets/cli.py registry` and `scripts/refresh-content-catalog.py --check` | pass |

Not run, deferred: `be25_cutover_pg` (its `Database::migrate` step fails with `Incompatible` on the
fixture; the test did not compile on its own tip before this change, so it carries no evidence either
way), the other `*_pg` suites, `hot_runtime`, `p07` to `p10`, `p12_load_contract` (known failures on
`main`), Windows and desktop-web captures, in-game captures of the merged starter cards and ranch
panels, and the workspace, clippy and balance suites.

## Left out, with the reason

- `phase/origins-living-equipment` (with its counters and factory fronts): 49 conflicts, reuses
  ADR-0048, wire 1.21, opcodes 0x94 and 0x95 and migration 1013, and its asset factory is unfinished
  (five wear sets, accessories and 38 icons missing; counters buildings not in the registry; uncommitted
  work in two worktrees). It needs its own renumbering to ADR-0053 or later, wire 1.25, migration 1016.
- `codex/origins-public-player-identity`: 17 conflicts in wire, accounts and runtime, migration `0011`
  already taken by character appearance; no PR, no ADR, never pushed.
- `phase/origins-gfx-perf` and `phase/origins-gfx-review`: measurement tooling cut from a base 169
  commits behind, 52 conflicts, never pushed; the shipped parts landed through #153 and #157.
- Already on `main`: `codex/origins-barter-labels`, `phase/origins-new-weapon-assets`,
  `phase/origins-new-wildlife-assets`.
