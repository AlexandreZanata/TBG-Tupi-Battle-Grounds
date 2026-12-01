# ADR-0025 evidence — fauna territories, chases, minimap and terrain

Branch `phase/origins-beta`, 2026-12-01. Decision:
[ADR-0025](../decisions/ADR-0025-fauna-territories-and-terrain.md). Raw
captures in `.local/evidence/ADR-0025/` and `.local/evidence/SR/SR13/`
(not committed); asset details in
[SR13](../sr/evidence/SR13-TOXODON-AND-ELDERS.md) and
[terrain textures](../assets/TERRAIN-TEXTURES.md).

## Tests run on this front

| Command | Result |
| --- | --- |
| `cargo test -p tbg-world-core` | All passed, including `adr0025_fauna_contract` (5: oriented bodies never overlap over 1,200 ticks; the elder replaces the 13th spawn, one alive; a struck toxodon strikes back with a visible strike; the ancestral's charge hits a character in line and misses one that steps aside; unfriendly or crowded territories are rejected) |
| `cargo test -p tbg-world-protocol` | All passed, including `adr0025_wire_contract` and the 1.4 fixtures |
| `p07`, `p08` (both), `p09`, `p10` server contracts and `p12_load_contract` on throwaway PostgreSQL 19 | 4, 1, 1, 2, 3 and 3 passed |
| `cargo test -p tbg-world-server --lib` | 18 passed |
| `cargo test -p tbg-world-client --lib -- game:: scenery::` | 17 passed (including the terrain array and mip chain) |
| `cargo test -p tbg-world-client --test af01_registry_contract` | 5 passed (registry revision 117) |
| Asset tests (`test_[cgrt]*.py`) and terrain tests | 39 and 9 passed |
| `cargo fmt --all -- --check`, catalog `--check`, registry `--check` | Clean |

Not run: the workspace-wide suite, WASM and Windows builds, browser play.

## Local play

Release server, four companion bots and the client in `--farm` mode:
capybaras, toxodons and a Capybara Elder render with their models and
nameplates; the raptor bites capybaras low and toxodons at neck height;
chases keep pace with fleeing prey; the minimap follows the player. The
three terrain proposals were captured at the same spot and camera
(`terrain-compare.png`). The Ancestral Toxodon's telegraph was verified by
core tests, not yet on screen (it appears after 12 toxodon spawns).

## Frame times (owner goal: p95 ≤ 8.33 ms, 1% low ≥ 120 FPS)

Owner's laptop, release, fullscreen 1920×1080, vsync off, farm script vs a
local server. Another project's render queue ran (load average 6–7).

| Scene | Entities | FPS | p50 | p95 | p99 | 1% low | > 16.7 ms | GPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Farm, ADR-0024 (load ≈ 7) | 2,313 | 364 | 2.36 | 4.66 | 8.42 | 94 | 2 | 0.58 ms |
| Farm, ADR-0025, terrain A (load ≈ 6–7) | 3,733 | 296 | 3.08 | 5.45 | 7.06 | 110 | 2 | 0.98 ms |

p95 meets the goal; the 1% low is still pending a quiet-machine run. The
splat terrain adds about 0.4 ms of GPU time per frame at 1080p.

## Pending

- Owner choice of terrain proposal (A is the default) and visual review of
  the Toxodon, its Ancestral, the Capybara Elder and the low bite.
- On-screen check of the ancestral's charge telegraph.
- Characters can still pass through animals when an animal walks into
  them; orders steer around bodies, movement keys do not.
- Windows and desktop-web parity; WebGL2 array textures to confirm.
