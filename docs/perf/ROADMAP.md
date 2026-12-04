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

Optimizations land only with before/after measurements of the same scene,
resolution, build and machine.

## Graphics Scalability & Performance Engineering

[GFX00–GFX14](GRAPHICS-SCALABILITY.md) extends PERF on the Living Skies and
Lunar Frontier baseline. The first work integrates the native profiling lab,
selective static LOD loading, the existing quality tiers, hardware advice and
display controls. The GFX report records native evidence and open validation.
