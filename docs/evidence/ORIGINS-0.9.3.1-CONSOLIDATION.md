# TBG Origins 0.9.3.1 — Consolidation & Verification Evidence

## Unified fronts

Branch `integrate/origins-0.9.3.1` unifies all open PRs and verified active local fronts onto `origin/main` (`3fdd13f7`):

- **PR #183** (`fix/origins-auto-farm-retarget`) — Auto-Farm retargeting fix.
- **PR #184** (`perf/origins-ultra-multiplayer-fluidity`) — Performance rules (`docs/perf/RULES.md`, `ADR-0058`, `ADR-0059`, `ADR-0060`), frame-rule checker, PERF15–16.
- **PR #185** (`fix/origins-hair-prepass`) — Vertex-alpha hair prepass fix (`third_party/bevy_pbr/src/render/pbr_prepass_functions.wesl`).
- **PR #187** (`feat/origins-ancestral-transit`) — Biome gateways (`assets/presentation/gateways.json`), Ancestral Materialization dissolve/wisp shaders, spatial portal audio (`ADR-0061`).
- **Lawless Frontier** (`ADR-0057`, migration `1018`, wire `1.29`) — Risk tiers, clans/parties/chat, world events, loot bags.
- **PR #186** (`feat/origins-running-stamina`, `ADR-0062`, wire `1.30`, rev `26`) — Authoritative running & stamina.
- **PR #188** (`feat/origins-justice-safe-zones`, `ADR-0063`, wire `1.31`, migration `1019`) — 100% safe Explorer City, mixed areas, 5 justice statuses, server nameplate colors.
- **PR #189** (`feat/origins-map-discovery`, `ADR-0064`, wire `1.32`, migration `1020`, rev `27`) — Fog-of-war map discovery & purchasable survey charts.
- **PR #190** (`feat/origins-world-expansion`, `ADR-0065`, rev `28`) — Square Explorer City (`180×180 m`), 6 icon-only district signposts, portal-free Beginners' City, 5 trail forests, Scorched Badlands, portal-only Sand & Frozen Deserts, 3 new biome gateway models.
- **PR #191** (`feat/origins-bandit-npcs`, `ADR-0066`, rev `29`) — 3 mounted bandit organizations with Alpha leaders, Bandit City (`region 14`), backend creature/loot tables, and shared-pass projection caching.
- **PERF17** (`perf/origins-ui-spawn-on-open`, `32a5e8cc` + `77a84225`) — Spawn-on-open Settings modal and Map atlas.
- **Creature Realism & Colossal Mounts** (`phase/origins-creature-realism-herbivores`) — Sculpted multi-LOD creature & human GLBs, rideable `tyrannosaurus-mount` & `brontosaurus-mount` with saddles, recipes, and profiles.
- **Landing page Full HD media & 4-part version support (`0.9.3.1`)** — Native `1920×1080@60fps` Ultra Vulkan gameplay videos (`hero.mp4`, `reel-city.mp4`, `reel-ride.mp4`, `reel-forest.mp4`, `reel-hunt.mp4`) and posters; 4-part version parsing across `.github/workflows/`, `packaging/linux/package.sh`, `ops/origins/release_pull*.py`, `scripts/origins-download-manifest.py`, and `tbg-origins-updater`.

Note on `phase/origins-living-civilization`: its gateway and Ancestral Materialization work was already ported via PR #187; its older `0.9.1` rectangular city layout (`ADR-0053`) was superseded by the owner's 2026-12-06 Square Explorer City + Beginners' City specification (`ADR-0065`).

## Verified local commands

- `cargo fmt --all -- --check` — pass
- `python3 scripts/refresh-content-catalog.py --check` — pass (rev `29`, 14 regions, 52 public ordinals)
- `python3 scripts/check-frame-rules.py` — pass
- `python3 tools/assets/cli.py registry --check` — pass (244 assets, rev `883`, 0 findings)
- `python3 -S tools/assets/world_surfaces/bake.py --check` — pass (554 GLBs, 1400 texture chains)
- `python3 -B -m unittest discover -s ops/origins/tests -p test_release_pull.py -v` — 5/5 pass
- `cargo test --locked -j 2 -p tbg-world-core` — 100% pass (incl. `adr0061_gateway_clearance`, `adr0065`, `adr0066`, `p06_content_contract`)
- `cargo test --locked -j 2 -p tbg-world-protocol` — 100% pass
- `cargo test --locked -j 2 -p tbg-world-backend --lib --test account_security --test adr0052_ranch_content --test distributed_fixes --test economy_fixes --test security_fixes --test integrity_and_concurrency --test protocol_v2` — 100% pass
- `cargo test --locked -j 2 -p tbg-origins-updater` — 8/8 pass (incl. `0.9.3 < 0.9.3.1 < 0.9.4`)
- `cargo test --locked -j 2 -p tbg-world-server --lib` — 28 passed, 8 ignored
- `cargo test --locked -j 2 -p tbg-world-client --lib --test af01_registry_contract` — 367 + 5 passed, 0 failed
- PostgreSQL 19 fixtures (`scripts/origins-db-fixture.sh`): `backend_migrations_pg`, `adr0064_map_discovery_pg`, `life_justice_pg`, `lawless_pg_test`, and live `0.9.3 (rev 24) -> 0.9.3.1 (rev 29)` `rebind-catalog` + `migrate` — 100% pass
- Release builds: `tbg-world-server`, `tbg-world-edge`, `tbg-world-client` — pass
- Full HD `1920×1080@60fps` Ultra Vulkan landing recordings verified via `ffprobe` and keyframe visual inspection.
