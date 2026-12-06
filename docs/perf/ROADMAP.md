# PERF — Performance first

## Owner goal (2026-11-30)

**120 FPS average, stable, without lowering the quality of the created
textures.** Stable means frame time p95 ≤ 8.33 ms and 1% low ≥ 120 FPS in
a declared scene, resolution and machine. Texture sizes, normal maps,
materials and the Stylized Realism look are not reduced to reach it
(ADR-0022). The [C024](../contracts/C024-observability-and-capacity.md)
server targets stay: tick processing p95 < 20 ms and p99 < 35 ms at 20 Hz.

Reference machine: the owner's laptop (RTX 4060 Laptop, i7-13620H, 165 Hz
panel, COSMIC on Wayland via XWayland). Reference scene: the offline
Ancestral Forest with the pilot, measured with
`tbg-world-client --raptor-prototype --fullscreen --profile 25 [--profile-orbit] --profile-report FILE`
on a release build. The online client is measured against the preview
with `--token-file FILE --connect wss://api.tupibg.com/ws --fullscreen
--profile 25 [--profile-walk] --profile-report FILE`. Xvfb runs measure correctness and GPU timings only:
its software presentation adds about 15–20 ms per frame.

## Cheap machines and full worlds (goal set 2026-12-05)

The owner asked for a lighter, faster game on every machine without losing
quality, and for multiplayer that keeps hundreds of players well served.
The targets below come from comparable online survival games. Palworld's
published minimum is a discrete GTX 1050, with low settings near 60 FPS.
Valheim's minimum is a GTX 500-series card. Albion Online subscribes each
player to a 10 m grid with inner and outer radii, the same design as this
server's AOI (C006, 32 m cells, 48 m enter and 56 m exit).

- **Cheap machine.** Intel UHD (Raptor Lake-P, no dedicated GPU), 1080p,
  automatic profile: **at least 60 FPS on average in all four regions, and
  in Explorer City with 25 other players in view.** Baseline (ADR-0044
  tiers): 58.9 (city), 65.9 (forest), 60.7 (river basin), 59.8 (highlands)
  FPS; main's High ran 17–22 FPS there.
  **Regions alone, met (2026-12-05):** 64.7, 70.1, 69.3 and 70.7 FPS on
  average, and no run below 62.9 FPS. **25 players, not met:** 41.4 FPS,
  up from 37.4. A GPU skin cache stopped at its payoff probe (PERF14): the
  depth passes are bound by crowd geometry, not by skinning math. The next
  lossless step is a leaner Low lighting path, in its own phase
  ([evidence](evidence/CROWDS-AND-SERVER-2026-12-05.md#goal-check-on-the-igpu)).
- **Full world on one server.** All four regions full (256 players, 64 per
  region), every region crowded into one plaza: **owner tick p99 at most
  8.75 ms, a quarter of C024's 35 ms**, so one core can carry four times
  this world. Downstream stays within C024's 32 KiB/s per client.
  Baseline: p95 10.2 ms, p99 15.6 ms, 13.5 KiB/s.
  **Met (2026-12-05):** owner thread p99 3.84 ms, full tick with encoding
  p99 6.23 ms, the same 13.5 KiB/s, byte-identical views
  ([evidence](evidence/CROWDS-AND-SERVER-2026-12-05.md#server-one-projection-pass-per-tick)).
- **Quality.** No profile loses detail it had. Changes that claim no
  visual change prove it with identical encoded views (server) or the
  same stills (client).
- **Strong machine.** High keeps its look; the 120 FPS target above stays
  the High goal. The RTX 4060 was power and thermally capped during this
  round, so its frame rate is reported, not judged.

### Rules that keep the base solid as features grow

These follow from the measurements above. Check a new feature against them
before it lands.
The complete set, with the client frame rules and the measuring protocol,
is in the [performance rules](RULES.md).

1. **Once per tick, not once per viewer.** On the server, work that does
   not depend on the recipient is built once per projection pass
   (`ProjectionPass`: AOI candidates per cell range, public rows per
   entity) and copied into each view. A new row field computes inside
   `public_row`, never per recipient. Per-view work stays linear in that
   view's rows, with no tree or map built per view.
2. **Capacity is a test, not a hope.** Run the capacity bench after any
   change to step, projection or rows:
   `cargo test --release -p tbg-world-server --lib capacity -- --ignored --nocapture`.
   The crowded owner p99 must stay at or below 8.75 ms. The bench also
   proves that the shared and the reference projection encode identical
   bytes.
3. **Every character counts three times on Low.** On the iGPU, each skinned
   mesh is skinned in the depth prepass, the shadow pass and the main pass,
   and the main pass is bound by per-pixel shading. A new piece of worn gear
   or mount equipment adds a skinned draw to every visible player.
   Measure it with `--crowd 25` on the Intel automatic profile.
4. **Lossless first, and proven.** A change that claims no visual change
   shows identical stills or identical encoded views. A reformulation of
   the same math that only moves rounding says so in its commit and
   contract entry, with the measured spread: one or two 8-bit levels, no
   bias in any channel, and larger differences at the same-build floor.
   Anything else is a proposal for the owner, measured and switched off.
5. **Shader cost is per pixel on cheap machines.** On the Intel iGPU the
   ground covers most of the screen, and its shader already spills
   registers at SIMD8. A new term in `terrain.wesl` or in shared lighting
   is measured on the Intel automatic profile before it lands. Prefer a
   uniform or a vertex attribute to a per-pixel texture read of a constant,
   and prefer straight-line code to branches that skip cheap math.

## Phases

Each phase reuses the owning module named below; none duplicates P, AF or SR work.

| Phase | Work | Owning module | State |
| --- | --- | --- | --- |
| PERF00 | Audit and baseline | P11–P13, SR00 evidence | Done: [evidence](evidence/PERF00-PERF02.md) |
| PERF01 | Profiling and diagnostics | Client `diagnostics.rs` and `profile.rs`; server C024 metrics | Done: offline scene and [online client](evidence/PERF01-ONLINE.md) (431–441 FPS, 1% low ≥ 169) |
| PERF02 | ECS and memory | Prototype forest | Done: static props as shared mesh instances (4,579 → 992 entities) |
| PERF03 | Rendering and materials | SR07, C022 | Measured: GPU < 1 ms per frame at 1080p; no change needed for the goal |
| PERF04 | LOD and crowd animation | SR07, SR08, AF08 | Planned: LOD files and reduced animation rates, measured with the Asset Lab |
| PERF05 | Asset streaming and chunks | SR06 | Planned (24 m ground chunks exist) |
| PERF06 | Prediction and interpolation | P08 client sync (C009) | Exists (prediction, 200 ms interpolation); measure under latency |
| PERF07 | AOI and replication | P08 server (C006–C008) | Exists; measured: 76-byte max snapshot, ~0.5 KB/s per player |
| PERF08 | Server and persistence | P07–P10 | Measured: world step p99 ≤ 0.25 ms with 6 bots |
| PERF09 | Load labs | AF09 Asset Lab, P12 loadtest | Exists; 25/spacing/percentiles added (SR09) |
| PERF10 | Integrated multiplayer | P11 | Linux client on the preview with bots verified (ADR-0023) |
| PERF11 | VPS preparation | ADR-0023 | Done |
| PERF12 | Classic retirement and Origins publication | ADR-0023 | Done (protected preview) |
| PERF13 | Consolidation and report | Reviewer | After a crowd profile and Windows/web |
| PERF14 | GPU skin cache: skin each vertex once per frame | Vendored `third_party/bevy_pbr` | Stopped at the SC00 gate 2026-12-05: a no-skinning probe recovered 1.1 ms of the 2.0 ms required at 25 players ([spec](../phases/PERF14-GPU-SKIN-CACHE.md), [report](../phases/PERF14-REPORT.md), [handoff](../phases/PERF14-HANDOFF.md)) |
| PERF15 | Ultra multiplayer fluidity: prediction on the authority's tick timeline, frame schedules in order | Client `game/sync`, `perf/executor.rs`, vendored `bevy_pbr` | Measured on the capture display 2026-12-06: local speed variation 16 to 35 % down to 3 to 4 %, update p50 5.4 to 3.3 ms alone; 95 FPS against the 120 target, bound by the render thread's present wait; real session not measured ([evidence](evidence/ULTRA-MULTIPLAYER-FLUIDITY-2026-12-06.md), [report](../phases/PERF15-REPORT.md)) |
| PERF16 | Performance core: frame core module, binding rules, CI check, write census and hidden UI inventory | Client `perf/`, [rules](RULES.md), `scripts/check-frame-rules.py` | Done 2026-12-06 ([ADR-0060](../decisions/ADR-0060-performance-core.md), [evidence](evidence/PERFORMANCE-CORE-2026-12-06.md)): HUD writes per idle frame 18 to 0; thin LTO measured and not adopted; 547 hidden UI nodes listed as debt |

Optimizations land only with before/after measurements of the same scene,
resolution, build and machine.
