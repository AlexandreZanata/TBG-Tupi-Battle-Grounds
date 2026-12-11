# Origins performance rules

These rules bind every change to a frame, tick, render or asset path, by a person or an agent
(owner decision of 2026-12-06, [ADR-0060](../decisions/ADR-0060-performance-core.md)). They
keep the game light and fluid on every machine as modules are added. The goals they serve are in
the [performance roadmap](ROADMAP.md): 120 FPS on Ultra on the reference laptop, at least 60 FPS
on an Intel UHD with the automatic profile, and a full world on one server core.

The client's frame core is `crates/tbg-world-client/src/perf/`. A new module builds on it and
does not choose its own threading, clock or timing tools.

Each rule states what to do, what was measured that made it a rule, and how to check it.

## The frame (client)

**F1. Install the frame core.** Every app that runs a play session calls `perf::install` after
its last plugin. Its schedules then run in order on the thread that owns their world
([ADR-0059](../decisions/ADR-0059-frame-schedule-executor.md)): about 170 systems of a few
microseconds each waited longer on thread wake-ups than they ran. No other code sets an
executor. Fan out inside a system (`par_iter`) only over items that each carry real work, with
a before and after capture.

**F2. A system with nothing to do costs nothing.** Filter with `Changed`, `Added`, a message
reader or a run condition instead of walking every entity each frame. The game's own 87 systems
cost 0.64 ms a frame in Explorer City (trace build). Check a new system's cost with
`--features system-trace`.

**F3. Write only what changed.** Assign through `set_if_neq`, or compare first: `Node`, `Text`,
colours, `Transform`, `Visibility` and material handles above all. A write makes layout,
propagation and extraction repeat their work for that entity; the HUD stored sixteen unchanged
components on every frame until the census showed them. Check with `TBG_WRITE_CENSUS`: with the
character standing still, the census lists only what moves on screen.

**F4. One clock.** Simulation advances in fixed steps and presentation blends between them
([ADR-0058](../decisions/ADR-0058-held-direction-prediction.md)). Frame code reads `Time`,
`Time<Fixed>` or `Session::frame_time`, never the wall clock: clocks read wherever a system
happened to run drew the local character with a 16 to 35 % speed variation.

**F5. Nothing blocks the frame.** No file or network I/O, sleep, `block_on` or contended lock
in a system. Work runs off the frame (asset server, `io_pool`, the transport and audio threads)
and its result comes back through a channel or an asset.

**F6. No garbage every frame.** Reuse buffers (`Local<Vec<_>>`), build a string only when its
value changed, and never log on every frame.

**F7. Bound what grows with the world.** Work proportional to visible players, entities or
messages has a cap per frame and carries the rest to the next one. The session loop reads at
most 17 messages a frame for this reason.

**F8. A closed panel is not in the tree.** Spawn a panel when it opens and despawn it when it
closes. The engine walks every UI node several times a frame, shown or not: 711 nodes, 547 of
them hidden, cost 1.0 ms a frame across the UI systems (trace build). Panels that hide with
`Display::None` are debt to pay down one panel at a time, not a pattern to copy. `TBG_HIDDEN_UI`
lists them, largest first.

**F9. A character costs once per pass and per player.** A new skinned part, light or entity
on a character multiplies by the players in view and by the depth, shadow and main passes.
Measure it with `--crowd 25` on Ultra and on the Intel automatic profile.

## The tick (server and core)

**S1. Once per tick, not once per viewer.** Work that does not depend on the recipient is built
once per projection pass and copied into each view (roadmap rule 1).

**S2. Capacity is a test.** After a change to step, projection or rows, run
`cargo test --release -p tbg-world-server --lib capacity -- --ignored --nocapture`. The crowded
owner p99 stays at or below 8.75 ms, and the encoded views stay byte-identical (roadmap rule 2).

**S3. The tick never waits.** The world step does no SQL, network or file I/O, and the core
reads no wall clock. Durable work runs on its own path, and an economic effect is acknowledged
only after its commit.

**S4. Time is not bought from the player.** The tick rate, the snapshot cadence and the input
delay are not changed to gain performance.

## The picture and its assets

**Q1. Quality is never the budget.** Ultra's picture, resolution and textures do not change to
gain time ([ADR-0022](../decisions/ADR-0022-stylized-realism.md)). Cheap machines are served by
the lower profiles ([ADR-0044](../decisions/ADR-0044-graphics-profiles-from-hardware.md)), and
no profile loses detail it had.

**Q2. Lossless first, and proven.** A change that claims no visual change shows stills at the
same-build floor (`--profile-still`) or identical encoded views (roadmap rule 4).

**Q3. Shader cost is per pixel on cheap machines.** A new term in the terrain or shared
lighting shaders is measured on the Intel automatic profile before it lands (roadmap rule 5).

**Q4. Share meshes and materials.** Instances of one mesh and one material draw as a batch. A
material per entity breaks the batch; per-instance variation goes in instance data. Static
props as shared instances took the forest from 4,579 to 992 entities (PERF02).

## Measuring

**M1. Before and after, interleaved.** Same scene, resolution, machine and build profile, in
alternating runs: `scripts/origins-fluidity-lab.py run`, then `report`. One run proves nothing.
Use separate runs for walking or farming and for `--still`, which freezes gameplay.

**M2. Check the host.** Another front's render or a capped GPU ruins a capture. Read the `load`
and `vram` columns of the report and the driver's slowdown state before judging a number.

**M3. Never time frames on Xvfb.** Use the lab's GPU-presented private display. The owner's real
session is measured only with the owner's permission.

**M4. Only measured values.** A number that was not measured is written as "not measured", and
a value is proposed until it is measured and reviewed.

**M5. Measure what ships.** Captures use release builds, never a debug or a trace build. A
trace build's times compare only with another trace build's.

**M6. Use the tools that exist.** `TBG_FRAME_TIMELINE` (per-frame pacing) in any build; with
`--features system-trace`, `TBG_SYSTEM_TRACE` (time per system), `TBG_WRITE_CENSUS` (components
written per frame) and `TBG_HIDDEN_UI` (hidden UI subtrees). The
[fluidity](evidence/ULTRA-MULTIPLAYER-FLUIDITY-2026-12-06.md) and
[performance core](evidence/PERFORMANCE-CORE-2026-12-06.md) evidence show each in use.
Set `TBG_SYSTEM_TRACE_STARTUP` with `TBG_SYSTEM_TRACE` to retain spans from the first 120
frames, before enough samples are available for the regular slow-frame detector.

**M7. Count Vulkan API calls separately.** For a private, single-swapchain Vulkan capture the
Mesa overlay can write `vulkan.csv` using `no_display,device=1,frame,submit,draw,draw_indexed,`
`draw_indirect,draw_indexed_indirect,draw_indirect_count,draw_indexed_indirect_count,`
`dispatch,dispatch_indirect,output_file=PATH` in `VK_LAYER_MESA_OVERLAY_CONFIG` and
`VK_LAYER_MESA_overlay` in `VK_INSTANCE_LAYERS` for the captured process. Avoid resizing or
switching presentation modes during this capture. The layer can overwrite the file when a
swapchain is recreated. `scripts/origins-fluidity-lab.py report DIR --json` reads that file
from the run directory and counts each intercepted indirect draw command once. It reports
all complete recorded intervals including any startup they contain. These counters measure
API calls per presentation, separate from GPU timings and the number of executed draws.
Add `acquire,acquire_timing,present_timing` to capture elapsed CPU-side Vulkan API call
durations. The report divides the sum of the interval times by the sum of the recorded
presentations. An acquire may be preceded by a separate wgpu fence wait, and the present
call can return before scanout. Measure those waits and display latency separately.

**M8. Time a region crossing on one clock.** Use `scripts/origins-fluidity-lab.py report DIR
--json --region-epochs` with a complete timeline from a GPU-presented run. The first nonzero
epoch establishes a region view. Later epoch changes include crossings and resets of the
current region view. The report counts the intervals ending in the two seconds before and
after each marker and omits pacing statistics for a truncated window. Confirm the actual
crossing with an independent route trace. Application frame cadence measures a different
event from display scanout.

## Before a core change lands

1. `python3 scripts/check-frame-rules.py` passes. It checks F1, F4 and F5 on the client
   sources; a new exception is listed in the script with its reason.
2. The affected schedule has a system trace before and after.
3. Lab captures alone and with `--crowd 25` on Ultra; the Intel automatic profile as well for a
   shader, character or light change.
4. Stills, if the change claims no visual change.
5. The capacity bench, if the server's step, projection or rows changed.
6. Evidence under `docs/perf/evidence/` with the source SHA, commands, results and what was not
   measured.

## Closed without new evidence

These were measured and rejected. Reopening one needs evidence that did not exist then.

- A GPU skin cache (PERF14): the depth passes are bound by crowd geometry, not skinning math.
- Removing skinned meshes from the depth prepass, and clustering lights on the CPU.
- A smaller or larger task pool, pinned threads or raised thread priorities (ADR-0059).
- An operating system setting as the fix for a cost inside the game.
