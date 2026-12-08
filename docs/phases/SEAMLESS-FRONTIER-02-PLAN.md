# Seamless Frontier, stage 2 of 2 — plan and shared conventions

Owner request of 2026-12-08: "Living Biomes, Infinite Horizons & Ancestral Arena".
Branch `feat/origins-seamless-frontier`, cut from `origin/main` at `29c9ad9d`
(Origins 0.9.4.2). Integration worktree `/data/tbg-origins-seamless`.

Stage 1 of Seamless Frontier ("new roads and portal reorganization") is not on
`main`, in any open pull request, or in any local worktree. This stage
therefore builds on what `main` has: `PassageKind::Road` (ADR-0065), biome
gateways on every portal (ADR-0061) and client-routed worn trails
(`world_layout/geometry.rs`). The arena connects by road, and roadside fauna
follows the existing trails and road passages.

## Numbers this branch takes

| Item | Current on `main` | This branch |
| --- | --- | --- |
| ADR | 0067 | 0068 Living Biomes and Infinite Horizons, 0069 Frontier Fauna Library, 0070 Ancestral Arena |
| Wire | 1.33 | 1.34 (arena intent `0x1f`, arena view `0xa6`) |
| Content catalog revision | 30 | 31 (`SEAMLESS_FRONTIER_REVISION`), set once at integration |
| Backend manifest revision | 16 | 17, set once at integration |
| Backend migration | 1021 | 1022 arena bouts |
| World migration | 0013 | none planned |
| Regions | 14 | 15: `ancestral-arena` (`online_id` 15) |

Workstream branches do not bump revisions, the wire version or migrations
except where this table assigns them. Integration sets the final values.

## Workstreams and file ownership

Each workstream runs in its own worktree on a branch cut from this plan's
commit and commits only its own paths. Integration merges them in order E, B,
C, A, then the arena work.

| Stream | Branch / worktree | Owns |
| --- | --- | --- |
| E Environment composition: horizons, relief, near/mid/far layers, natural borders, flora placement, atmosphere profiles | `seamless/environment` · `/data/tbg-origins-seamless-env` | `game/scene/sky*`, `game/scene/atmosphere/`, `assets/shaders/sky.wesl`, `assets/shaders/terrain.wesl`, `game/world_dressing/`, `game/world_layout/`, `scenery/` placement tables, new `game/landscape/`, `assets/presentation/landscapes.json`, avatar-root and ground-pick height consumers |
| B Botany: new plants, biome rocks and far clusters | `seamless/botany` · `/data/tbg-origins-seamless-botany` | `tools/assets/generators/prehistoric_flora/`, new botany generator modules, `asset_source/environment/flora_*` and `rock_*`/`cluster_*`, `assets/environment/<its ids>/`, `docs/assets/SEAMLESS-BOTANY.md` |
| C Creatures: fauna library, ambient life, roadside fauna, hunting economy, fauna side quests | `seamless/fauna` · `/data/tbg-origins-seamless-fauna` | creature generators, `asset_source/creatures/<new ids>`, `assets/creatures/<new ids>/`, `game/ambient_life/`, creature audio profiles, `tools/world/generate_frontier_fauna.py` (the only writer of region `species`/`territories`/fauna `spawn_pads`), `content/genetics`, `content/backend/{creatures,loot_tables,items}`, `content/ground-loot.json`, `content/backend/quests/side_seamless_fauna.json` |
| A Architecture: coliseum kit and outlaw organization kits | `seamless/architecture` · `/data/tbg-origins-seamless-arch` | new kit generators, `asset_source/environment/arena_*` and `outlaw_*`, `assets/environment/arena_*` and `outlaw_*`, `docs/assets/SEAMLESS-ARCHITECTURE.md` |
| R Arena rules and integration | this branch | core arena rules, server, protocol, arena UI, `tools/world/generate_arena.py`, `tools/world/generate_outlaw_quarters.py`, region files for `ancestral-arena`, `river-basin` passages, `bandit-city` structures, arena quests, ADR-0070 |

Shared files that several streams change are merged by integration:
`assets/registry.json` (union of asset entries, revision recounted),
`content/catalog.json` and `content/embedded.rs` (re-run
`scripts/refresh-content-catalog.py`), `content/backend/manifest.json`
(re-run `scripts/refresh-backend-manifest.py`), `crates/tbg-world-client/src/game/mod.rs`
plugin lists, and i18n tables. Content generators are idempotent and are
replayed in order after each merge.

## Host rules for every stream

- Cargo: one package per invocation, at most two jobs, under the nonblocking
  host lock `/tmp/tbg-validation-$(id -u).lock`; exit 75 means retry later.
  `/data/tbg-origins-seamless-work/qa/locked.sh LOG TARGET WORKDIR 'cmd'`
  retries for you. Each worktree uses its own `CARGO_TARGET_DIR` under
  `/data`. Native client builds need
  `PKG_CONFIG_PATH=/home/iiii/PESSOAL-PROJETOS-ALEXANDRE/TBG-Tupi-Battle-Grounds/.local/native-deps/root/usr/lib/x86_64-linux-gnu/pkgconfig`.
- Blender: wrap every Blender run (`tools/assets/cli.py build|preview|roster`)
  in `flock /tmp/tbg-seamless-blender.lock`. The machine has one 8 GB GPU and
  about 12 GB of free RAM.
- GPU captures and frame timing: the private GPU-presented display
  (`scripts/origins-private-display.py`) under
  `flock /tmp/tbg-gpu-capture-$(id -u).lock`. Never time frames on Xvfb.
  Frame numbers come from release builds.
- Temporary files go under `/data/tbg-origins-seamless-work/tmp/<stream>`
  (`TMPDIR`); the root disk has about 11 GB free.
- Stop only processes you started, by PID. Never push, merge, deploy or touch
  another worktree, `legacy/` or `archive/`.
- Code, comments, docs and commits in English; owner reports in Portuguese.
  Every Rust file starts with a `//!` responsibility line; one responsibility
  per module, 100–350 lines, `<domain>/<concern>.rs` with `mod.rs` façades.
- Performance: `docs/perf/RULES.md`. Run `python3 scripts/check-frame-rules.py`.
  Ultra keeps every near detail; distant layers carry the savings.

## Ancestral Arena layout (shared by A, E and R)

Region `ancestral-arena`, `online_id` 15, bounds `[-7000, 7000]` cm on both
axes (140 × 140 m), default risk Green. The road arrives from River Basin at
the south edge. Coordinates are region centimetres; +z is north.

| Element | Geometry |
| --- | --- |
| Coliseum centre | `(0, 400)` |
| Combat field (sand) | ellipse, semi-axes 4400 (x) × 3600 (z): 88 × 72 m |
| Field barrier | low wall 1.2 m high on the field edge, four 6 m gates at N, S, E, W |
| Spectator walkway | ring from the field edge out to semi-axes 4800 × 4000, walkable, Green |
| Stands | tiered seating ring from 4800 × 4000 to 5600 × 4800, rising to 8 m, not walkable |
| Outer wall | 5600 × 4800 to 5750 × 4950, 10–12 m with arches, eight towers |
| Monumental gates | S (main, faces the road) and N: 8 m tunnels through stands and wall |
| Preparation halls | E and W: 12 m wide cuts through stands and wall; return pads after a defeat |
| South forecourt | `z` from -7000 to about -4550: arrival, Arena Master's booth, stable handlers, banners, braziers |
| River Basin road | `river-basin/arena-road` trigger near `(-2200, 4340)`; arrival pad `river-basin/arena-arrival` near `(-2200, 3700)` |

Kit pieces follow the existing Asset Factory kit conventions (origin, axes,
yaw and footprint as in `explorer_city` and `outpost_kit`). The walkable model
stays two-dimensional: stands, walls and towers become obstacle rectangles,
the barrier is segmented rectangles with gate gaps, and the field ellipse is
an arena rule area.

## Target composition by biome (owner list, condensed)

- Forests: dense canopies at several heights, vegetated slopes, giant ferns,
  conifers, valleys, distant clearings, mist between trees.
- River Basin: distant rivers, riparian woods, marsh, wet slopes, rocks,
  aquatic plants.
- Highlands: hills, deep valleys, escarpments, fossil formations, altitude
  forests, naturally shaped mountains.
- Sand Desert: big dunes and dune chains, canyons, mesas, eroded rocks,
  oases, sparse vegetation, dust. No green rainforest on its horizon.
- Frozen Desert: snow ranges, glaciers, conifer forests, frozen lakes, snowy
  slopes, exposed rock, cold mist.
- Scorched Lands: volcanic formations, basalt columns, dead forests, darkened
  rock, ash, arid valleys, hardy plants.
- Bandit City: arid hills, dry woods, rock formations, distant fortifications,
  ruins, camps, thorny plants.
- Ancestral Arena: river and highland continuity around a monumental coliseum.
