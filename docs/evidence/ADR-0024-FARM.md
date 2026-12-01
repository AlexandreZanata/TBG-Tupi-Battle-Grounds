# ADR-0024 evidence — fluid movement, the capybara farm and Evolution

Branch `phase/origins-beta`, 2026-11-30/12-01. Decision:
[ADR-0024](../decisions/ADR-0024-fluid-movement-farm-and-evolution.md).
Raw captures and reports are in `.local/evidence/ADR-0024/` (not committed);
asset renders in `.local/evidence/SR/SR12/` and
[SR12 evidence](../sr/evidence/SR12-GAIT-AND-CAPYBARA.md).

## Tests run on this front

| Command | Result |
| --- | --- |
| `cargo test -p tbg-world-core` | All passed, including `adr0024_farm_contract` (3) and the updated `p06_content_contract` |
| `cargo test -p tbg-world-protocol` | All passed, including `adr0024_wire_contract` (2) and the 1.3 fixtures |
| `cargo test -p tbg-world-server --lib` | 18 passed |
| `p07`, `p08` (both), `p09`, `p10` server contracts on throwaway PostgreSQL 19 | 4, 1, 1, 2 and 3 passed |
| `p12_load_contract` via `scripts/origins-db-fixture.sh` | 3 passed |
| `cargo test -p tbg-world-client --lib -- game:: scenery::` | 16 passed (sync, transport, pathing, world layout, ground noise) |
| `cargo test -p tbg-world-client --test af01_registry_contract` | 5 passed (registry revision 103) |
| Asset unit tests (`test_[cgrt]*.py`) | 35 passed |

Not run: the workspace-wide suite, WASM and Windows builds, browser play.

## Local end to end

Release server, four companion bots and the client in `--farm` mode on a
local PostgreSQL. The character walked through the passage, engaged
capybaras, earned experience (260 → 940 in about two minutes), grew from
Juvenile to Adult to Alpha, took defensive bites, died and respawned.
Experience survived reconnects (durable column). Captures show the dressed
ground, the pond with reeds, capybaras grazing, fleeing and lying dead,
impact puffs, target rings and the experience bar.

## Preview deployment (owner approval of 2026-12-01)

| Step | Result |
| --- | --- |
| First install of `56b870c2` | The rebind refused a schema-2 database; the script restarted the previous release with the database unchanged |
| Fix | Migrate under the previous catalog, then rebind; rehearsed on a fixture built by the previous release's own binary |
| Install `ce6011de` | Dump in `/var/backups/tbg-origins/`, migrations `{1,2,3}`, catalog rebound, `mode=Preview` ready |
| Checks | 6 bot sessions, public upgrade `101`, rejected upgrades/handshakes 0 |
| Client against the preview | Farmed, evolved Adult → Alpha, died and respawned (captures) |

No stored character stood where the new pond obstacle lies. Caddy and the
other projects on the host were not touched.

## Performance (owner goal: p95 ≤ 8.33 ms, 1% low ≥ 120 FPS)

Owner's laptop, release build, fullscreen 1920×1080, vsync off. Another
project's Blender render ran during these runs (load average 6–23).

| Scene | FPS | p50 | p95 | p99 | 1% low | > 16.7 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Farm vs local server, before the effect and pooling fixes | 323 | 2.65 | 5.52 | 8.42 | 87 | 7 |
| Farm vs the preview, after the fixes (load ≈ 7) | 364 | 2.36 | 4.66 | 8.42 | 94 | 2 |

p95 meets the goal; the 1% low does not under that load and is pending a
re-measure on a quiet machine. GPU work is 0.58 ms per frame; the
remaining long frames are mostly outside the game's systems.

## Pending

- Re-measure the farm scene on a quiet machine; trace any remaining
  hitches if the 1% low stays below 120 FPS.
- Visual review of the rebuilt raptor and the capybara (owner).
- Proposed balance: farming is fast (Alpha in about two minutes) and the
  character has no health regeneration outside respawn.
- Windows and desktop-web parity for every new visual (contract rows pending).
