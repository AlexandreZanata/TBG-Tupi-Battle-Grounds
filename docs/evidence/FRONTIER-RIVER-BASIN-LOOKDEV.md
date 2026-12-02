# Frontier river basin look development

**Reference**. The installed Linux release is `origins-v0.3.0` (`eadfa301`). At the start of this work, `origin/main` was `9f57a92b`. Its shipped renderer, assets and content matched that release. The client example used to assert a hunting scenario had changed. The new graphics and rendering probe are in `6337b921` and `630592af`.

## What changed in the four matched views

The installed release and the integrated 64-asset catalog ran the same 19-stop native gameplay tour at 1920 × 1080. Each pair preserves the full frame. The right-side images use client SHA-256 prefix `25ad5930`. Wildlife advances independently between runs. The integrated tour also includes close mounted firing views. Frame 11 shows the blunderbuss flash against the shaded forest and frame 12 shows the carbine flash against the fence.

| Camera and subject | Inspection |
| --- | --- |
| Plaza | The road beds blend through the central clearing. Broken wheel marks follow the authored paths and loose grit is more visible away from compact soil. [Before and after](media/river-basin/plaza.webp) |
| Mount Stable | The trees show warm trunks and separate leaf groups behind the seven-choice panel. The foothills form a sloped horizon behind the nearby trees. The panel obscures much of the building. [Before and after](media/river-basin/stable.webp) |
| Lagoon | Individual light and dark crowns read through the haze. Three baked mountain bands and the outer terrain give the far bank depth. The pond is small in this wide view. [Before and after](media/river-basin/lagoon.webp) |
| Mounted Carnotaurus | The foreground retains its saddle, firearm and red scales. Sunlight picks out the branching silhouettes against the sky behind the rider. [Before and after](media/river-basin/rider.webp) |

The broadleaf atlas previously stored linear colour values directly in an sRGB image. The two revised assets encode the colour for sRGB sampling, preserve alpha in PNG, and use glTF MASK at 0.5. Foliage cutouts occupy 12.4% of the near crown strip and 11.8% of the far strip. Each tree uses one material. Folded outer leaves use another strip of the same atlas. Both published near meshes contain 5,502 triangles, down from 5,880. The far meshes contain 1,982. Both near models were also inspected in Blender Cycles. [Tree generator](../../tools/assets/generators/forest_kit/broadleaf.py) · [Leaf atlas](../../tools/assets/generators/forest_kit/leaf_atlas.py)

The terrain stores the distance to a route centre in the existing vertex colour stream. Travel wear appears in the shared ground shader. The wet layer's original weight is recovered from the normalized weights. The near hills begin outside the walkable region. On the water, the reflected cloud direction follows the viewer and crossing ripples reveal sand ridges and pebble edges at shallow depths. [Terrain shader](../../assets/shaders/terrain.wesl) · [Pond shader](../../assets/shaders/water.wesl)

## Rendering budget

In the separate eight-second instrumented Outpost walk, the final 182 Vulkan presents (88–269) used **53 submitted draw commands at median and 58 at P95**. The minimum was 51 and the maximum was 58. The tracking table recorded zero overflow. Indirect-count commands can submit multiple draws. The earlier Homesteads probe also measured 53 and 58. [Homesteads measurement](FRONTIER-HOMESTEADS-RELEASE.md#submitted-draw-commands)

At the final probe sample, the render world referenced **30 distinct mesh materials across 307 extracted material instances**. The main world contained 1,743 mesh entities, including hidden and distance-culled entities. One directional light projected one 2,048 px cascade. Zero point and spot lights projected shadows. The probe counted 136 prepared textures with 192,289,680 descriptor bytes. The FPS test runs separately from the Vulkan wrapper. [Material probe](../../crates/tbg-world-client/src/profile/render_assets.rs) · [Shadow probe](../../crates/tbg-world-client/src/profile/lights.rs)

The full integrated renderer and all 64 assets were also exercised in the same independent walk. Across its final eight seconds, Vulkan presents 114–265 submitted **51 minimum, 53 median, 58 P95 and 58 maximum** commands, with zero overflow. The render-world sample counted 30 distinct mesh materials across 306 extracted instances, 3,137 main-world entities including 1,760 mesh entities, and 139 prepared textures totalling 193,076,112 descriptor bytes. A single directional cascade used a 2,048 px shadow map. This figure describes the instrumented, single-player camera path. The seven-session frame-time measurements below used normal Vulkan submission. The original files are `integrated-draw/draws.csv`, `integrated-draw/draw-summary.json` and `integrated-draw/render.json` in the durable archive.

The registered creature and saddle textures already separate their materials. The figures below sample the fifth and 95th percentiles of roughness in texels covered by the published LOD0 mesh UV triangles. The sampled creature atlases were 512 px and saddle atlases were 128 px. Metalness at both percentiles was zero.

| Published asset | Roughness P5–P95 |
| --- | ---: |
| Starter raptor | 0.576–0.741 |
| Crimson Carnotaurus | 0.380–0.671 |
| Iron Ankylosaurus | 0.400–0.780 |
| Capybara | 0.796–0.831 |
| Terror bird | 0.302–0.820 |
| Toxodon | 0.608–0.859 |
| Raptor, Carnotaurus and Ankylosaurus saddles | 0.522–0.922 across the three |

## Work-front frame times

Two isolated seven-session fixtures used the RTX 4060 Laptop GPU, Vulkan, a 1920 × 1080 private accelerated Xwayland window and VSync off. Each run warmed for five seconds after readiness, then sampled the walk and hunt for 15 seconds each. The installed release was measured before the source edits. Other jobs used the host during this work. The two pre/post workloads and the recorded native fields are shown here.

| Work-front run | Seconds | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | ECS / mesh entities |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Installed baseline, walk | 15.01 | 2,329 | 155.21 | 6.44 | 22.78 | 32.50 | 25.33 | 54.14 | 3,738 / 1,767 |
| Installed baseline, hunt | 15.03 | 2,777 | 184.78 | 5.41 | 19.17 | 31.69 | 25.52 | 68.56 | 3,738 / 1,767 |
| Graphics candidate, walk | 15.01 | 3,487 | 232.35 | 4.30 | 6.98 | 9.90 | 78.05 | 24.95 | 3,738 / 1,767 |
| Graphics candidate, hunt | 15.00 | 2,725 | 181.64 | 5.51 | 9.00 | 10.95 | 78.39 | 16.25 | 3,738 / 1,767 |

All four mean frame rates exceeded 120 FPS. All four 1% lows fell short of 95 FPS in these runs. The installed walk alternated between approximately 300 and 55 frames per second in multi-second intervals. Its main-world update P99 was 26.04 ms, while its opaque GPU pass averaged 1.34 ms. The same installed release had previously measured 316.45/175.16 FPS on the walk and 304.87/162.69 FPS in the hunt. That earlier production-package result is historical evidence. Mean frame time is the reciprocal of the native mean FPS. [Profile fixture](../../scripts/origins-frontier-profile.sh)

## Integrated frame pacing before the CPU revision

Client `25ad5930` and server `b07cfe81` ran with the complete 64-asset registry, revision 250 (`c7d6d9f2`), and the revision 10 gameplay catalog. Four shader files and four broadleaf GLBs matched their graphics-branch SHA-256 digests. The existing binaries and assets of installed release `eadfa301` supplied the comparison. Both games ran on the same private accelerated Xwayland display with Vulkan, VSync off and a 1920 × 1080 viewport. After five seconds of warm-up, the client collected 15 seconds of wall time per scene. The walks followed the same camera orbit and the hunts used the normal player command path. For each version, six independent WebSocket connections saw the mounted seventh participant in at least 413 snapshots each.

| Run in execution order | Seconds | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | Frames >16.7 ms | ECS / mesh entities |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Integrated walk | 15.00 | 4,114 | 274.21 | 3.65 | 5.11 | 6.65 | 110.47 | 21.48 | 3 | 3,761 / 1,784 |
| Integrated hunt | 15.00 | 4,090 | 272.60 | 3.67 | 4.96 | 6.75 | 103.99 | 43.95 | 2 | 3,761 / 1,784 |
| Installed walk | 15.01 | 4,211 | 280.63 | 3.56 | 4.76 | 5.69 | 153.68 | 12.37 | 0 | 3,738 / 1,767 |
| Installed hunt | 15.00 | 3,669 | 244.55 | 4.09 | 5.77 | 7.01 | 118.34 | 12.68 | 0 | 3,738 / 1,767 |

All four timed windows cleared 120 mean FPS and 95 FPS at the 1% low. Integrated hunt mean FPS rose by 11.5%, while the integrated walk and hunt 1% lows fell by 28.1% and 12.1%. The preceding main-world update occupied 34.17 ms of the integrated hunt's longest 43.95 ms frame. The opaque GPU pass averaged 1.165 ms on installed hunt and 1.169 ms on integrated hunt. On the walk the corresponding timings were 1.322 and 1.446 ms. The update P99 changed from 4.78 to 5.86 ms on the walk and from 6.13 to 5.85 ms on the hunt. Per-pass values are averages. The probe records individual wall and main-world update times, but cannot attribute an individual slow frame to a particular ECS system or GPU pass.

A preceding installed attempt under `baseline/` measured 144.98/26.71 FPS on the walk and 148.98/24.92 on the hunt. Read-only process sampling recorded Blender using up to 13.26 CPU cores during the fixture. The clean comparison above uses `integrated/` followed by `baseline-quiet/`. The process sampler recorded zero CPU use by Blender, Rust and the tracked C compilers/linkers in both clean runs. All attempts are retained.

## Equipment update, counterbalanced comparison

Final client SHA-256 prefix `d0969aafbead` includes the equipment-ID, inactive right-arm and muzzle update changes. The two complete comparisons ran in opposite order. One started with the revised client, the other with the installed release. All four fixtures used the same private Vulkan display, one mounted game client, six independent WebSocket witnesses and the same 15-second route and hunting scripts. No tracked Blender or compiler process used CPU during any recorded scene. The table preserves both repetitions of this final executable. The preceding section covers the earlier integrated executable.

| Pair | Build | Scene | Seconds | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | Frames >16.7 ms | ECS / meshes |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BA | Final | Walk | 15.01 | 3,738 | 249.12 | 4.01 | 6.45 | 8.07 | 106.51 | 16.37 | 0 | 3,761 / 1,784 |
| BA | Final | Hunt | 15.00 | 4,153 | 276.83 | 3.61 | 5.84 | 7.54 | 111.47 | 14.72 | 0 | 3,761 / 1,784 |
| BA | Installed 0.3.0 | Walk | 15.00 | 3,967 | 264.39 | 3.78 | 5.96 | 7.31 | 113.33 | 17.67 | 1 | 3,738 / 1,767 |
| BA | Installed 0.3.0 | Hunt | 15.01 | 3,969 | 264.47 | 3.78 | 5.72 | 7.24 | 114.94 | 16.18 | 0 | 3,738 / 1,767 |
| AB | Installed 0.3.0 | Walk | 15.00 | 4,454 | 296.86 | 3.37 | 5.31 | 6.74 | 115.58 | 16.28 | 0 | 3,738 / 1,767 |
| AB | Installed 0.3.0 | Hunt | 15.01 | 2,760 | 183.91 | 5.44 | 9.85 | 11.52 | 77.55 | 18.33 | 1 | 3,738 / 1,767 |
| AB | Final | Walk | 15.00 | 3,178 | 211.82 | 4.72 | 7.85 | 10.28 | 87.01 | 14.15 | 0 | 3,761 / 1,784 |
| AB | Final | Hunt | 15.00 | 3,994 | 266.20 | 3.76 | 5.67 | 6.96 | 119.94 | 16.54 | 0 | 3,761 / 1,784 |

The table below pools the native frame-time arrays from both repetitions of each build and scene. Mean FPS is the frame count divided by the summed durations. The 1% low is 1,000 divided by the mean of the slowest `floor(N/100)` frame durations in milliseconds. This matches the in-game definition. The profile stores its raw arrays to 0.01 ms. The frame percentiles use nearest rank. The slow-frame count sums the two native counters. [Frame-window implementation](../../crates/tbg-world-client/src/diagnostics.rs)

| Build | Scene | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | Frames >16.7 ms | Update P99, ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Installed 0.3.0 | Walk | 8,421 | 280.62 | 3.56 | 5.72 | 7.10 | 113.96 | 17.67 | 1 | 6.11 |
| Installed 0.3.0 | Hunt | 6,729 | 224.19 | 4.46 | 8.45 | 10.82 | 83.65 | 18.33 | 1 | 8.95 |
| Final | Walk | 6,916 | 230.47 | 4.34 | 7.18 | 9.24 | 92.63 | 16.37 | 0 | 7.84 |
| Final | Hunt | 8,147 | 271.51 | 3.68 | 5.72 | 7.35 | 115.08 | 16.54 | 0 | 6.06 |

The 30-second paired comparison meets the 120 FPS mean in both final scenes. The hunt exceeds the 95 FPS low target at 115.08. The walk measures 92.63, 2.37 FPS below target. The corresponding installed lows were 113.96 and 83.65 for walk and hunt. All 15,063 final frames across the balanced pairs finished in under 16.7 ms. The final walk and hunt maxima were 16.37 and 16.54 ms.

The two individual low-FPS windows were an installed hunt and a final walk. Their median system-wide sampled clock readings were 1.68 and 2.17 GHz, versus 2.79 and 3.02 GHz in the opposite-order repetition of those same scenes. The game's median CPU consumption held between 3.58 and 3.69 logical cores in all four final windows. In the slower final walk, the main-world update P99 was 8.62 ms, versus 6.71 ms in the other final walk. The corresponding mean opaque GPU costs were 1.431 and 1.363 ms. These measurements are consistent with a CPU pacing contribution. A machine-wide mean clock cannot identify or attribute the frequency of a particular rendering thread. No system clock policy or affinity changed.

The three corrected-client runs were themselves free of tracked build/bake use, including the run whose installed partner overlapped Blender. Pooling **all three corrected-client runs for descriptive coverage** yields 245.78 / 98.13 FPS for the walk (11,063 frames) and 265.15 / 115.48 FPS for the hunt (11,934 frames). There were zero frames above 16.7 ms. The two matched pairs above supply the before/after comparison.

All eight individual native reports, physical-display settings, hardware traces, witness checks and immutable binary/registry digests are in `final-ba/`, `ref-ba/`, `ref-ab-quiet/` and `final-ab-quiet/`. `balanced-profile-summary.json` contains the pooled results and individual long frames, including the preceding main-world update time.

An earlier installed-first pair overlaps a separate host Blender render (`creature_realism_studio.py`). The process log establishes the interference, and the controller repeated that entire order. The earlier measurements remain available in `ref-ab/`, `final-ab/` and `initial-balanced-summary.json`.

| Initial pair | Mean FPS | 1% low FPS | P95, ms | P99, ms | Maximum, ms | Blender median / peak CPU cores during sample |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Installed 0.3.0 walk | 190.65 | 26.63 | 17.67 | 31.20 | 51.42 | 1.25 / 13.54 |
| Installed 0.3.0 hunt | 212.69 | 26.97 | 13.24 | 30.55 | 59.96 | 1.01 / 14.43 |
| Final walk | 276.40 | 119.98 | 5.57 | 7.18 | 14.17 | 0.00 / 0.00 |
| Final hunt | 252.42 | 115.91 | 5.91 | 7.43 | 12.96 | 0.00 / 0.00 |

## Private CPU-affinity diagnostic

The Linux hybrid CPU exposes logical CPUs 0–11 as its six performance cores with SMT and 12–15 as efficiency cores. The game normally has access to all 16 logical CPUs. One additional installed/final pair used `taskset -c 0-11` only when starting the game client. Each client process confirmed its effective CPU list through `/proc`. Other processes kept their original affinity. The engine may size worker pools according to the number of visible CPUs.

| Restricted client | Scene | Mean FPS | 1% low FPS | P95, ms | P99, ms | Maximum, ms | Frames >16.7 ms | Mean opaque GPU, ms | Blender median / peak CPU cores |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Installed | Walk | 325.94 | 117.56 | 4.51 | 6.49 | 15.32 | 0 | 1.432 | 0.00 / 0.00 |
| Installed | Hunt | 310.56 | 83.56 | 4.52 | 6.80 | 25.94 | 8 | 1.217 | 0.00 / 0.00 |
| `d0969aaf` | Walk | 276.18 | 71.50 | 4.94 | 9.96 | 28.80 | 10 | 1.474 | 1.02 / 10.07 |
| `d0969aaf` | Hunt | 254.45 | 65.06 | 5.53 | 10.68 | 25.58 | 13 | 1.787 | 1.02 / 8.61 |

A separate Blender render began during the `d0969aaf` diagnostic. The different background workloads prevent a causal comparison of affinity. The default-affinity game profile above remains the field measurement. `ref-ab-pcores/`, `final-ab-pcores/` and `affinity-diagnostic.json` preserve all observations. The archive's `method/` directory contains the CPU, GPU and staging drivers, the sample aggregation code, and the private affinity harness.

## Map update, final default-affinity comparison

Build `cfa6fd29`, release client SHA-256 prefix `2ef07f283f84`, moves radar markers without invalidating the desktop layout at each frame. The pair order was installed–candidate, then candidate–installed, each against its corresponding server build and asset set. The native Vulkan presentation, default Linux CPU affinity, tour, six WebSocket witnesses, viewport, warm-up and 15-second sample periods match the preceding field comparisons.

| Pair | Build | Scene | Seconds | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | Frames >16.7 ms | ECS / meshes |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| AB | Installed 0.3.0 | Walk | 15.00 | 3,671 | 244.69 | 4.09 | 6.97 | 8.80 | 96.76 | 24.41 | 2 | 3,738 / 1,767 |
| AB | Installed 0.3.0 | Hunt | 15.00 | 3,960 | 263.97 | 3.79 | 6.75 | 8.49 | 106.18 | 11.66 | 0 | 3,738 / 1,767 |
| AB | Map revision | Walk | 15.01 | 3,774 | 251.51 | 3.98 | 7.34 | 9.35 | 95.24 | 14.76 | 0 | 3,761 / 1,784 |
| AB | Map revision | Hunt | 15.00 | 3,471 | 231.37 | 4.32 | 7.69 | 9.55 | 93.44 | 16.46 | 0 | 3,761 / 1,784 |
| BA | Map revision | Walk | 15.00 | 3,470 | 231.31 | 4.32 | 8.08 | 9.96 | 89.42 | 17.55 | 1 | 3,761 / 1,784 |
| BA | Map revision | Hunt | 15.01 | 3,716 | 247.65 | 4.04 | 7.41 | 9.54 | 92.31 | 14.77 | 0 | 3,761 / 1,784 |
| BA | Installed 0.3.0 | Walk | 15.01 | 3,835 | 255.54 | 3.91 | 7.31 | 9.40 | 93.99 | 21.49 | 1 | 3,738 / 1,767 |
| BA | Installed 0.3.0 | Hunt | 15.01 | 3,492 | 232.71 | 4.30 | 7.90 | 9.73 | 95.16 | 13.06 | 0 | 3,738 / 1,767 |

The two raw arrays per build and scene were joined using the same frame-window definition described above. Every recorded frame contributes to the pooled mean and the slowest 1% is selected across both repetitions.

| Build | Scene | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | Frames >16.7 ms | Update P99, ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Installed 0.3.0 | Walk | 7,506 | 250.11 | 4.00 | 7.13 | 9.24 | 95.06 | 24.41 | 3 | 7.80 |
| Installed 0.3.0 | Hunt | 7,452 | 248.34 | 4.03 | 7.38 | 9.23 | 98.80 | 13.06 | 0 | 7.75 |
| Map revision | Walk | 7,244 | 241.41 | 4.14 | 7.71 | 9.68 | 92.12 | 17.55 | 1 | 8.16 |
| Map revision | Hunt | 7,187 | 239.51 | 4.17 | 7.54 | 9.55 | 92.85 | 16.46 | 0 | 7.86 |

The corrected 64-asset package exceeds 120 mean FPS in both scenes. The pooled 1% lows are **92.12 FPS on the walk** (2.88 below 95) and **92.85 FPS in the hunt** (2.15 below 95). The corresponding installed lows are 95.06 and 98.80 FPS. The corrected package had one frame above 16.7 ms across 14,431 frames. Its maximum frame times were 17.55 ms and 16.46 ms. The full four-fixture controller recorded 236 host samples with AC online, battery outside the discharging state and zero tracked Blender/compiler CPU use. No CPU affinity or system power policy was changed.

The six witnesses saw the mounted participant in at least 411 snapshots each. The native JSONs, startup digests, host clocks, tracked background CPU use and compositor geometry appear under `ref-ab-map-ac/`, `final-ab-map-ac/`, `final-ba-map-ac/`, `ref-ba-map-ac/`. The pooled result is `map-balanced-summary.json`.

### Earlier run interrupted by power loss

The adapter was disconnected during an earlier four-fixture series. Before the series the kernel reported AC online. During the second pair the kernel reported AC offline and the battery discharging. The final hunt read a median 780 MHz and 18.35 W on the GPU during discharge, versus 2,175 MHz and 59.82 W on its first hunt. The installed release also slowed in the second pair. These rows remain part of the record. The controlled comparison above began after the adapter was reconnected. Its power trace covers each individual game window.

| Original series | Build | Scene | Mean FPS | 1% low FPS | P95, ms | P99, ms | Maximum, ms |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| AB | Installed 0.3.0 | Walk | 323.19 | 133.77 | 4.58 | 6.49 | 14.41 |
| AB | Installed 0.3.0 | Hunt | 296.86 | 114.25 | 4.51 | 5.67 | 42.26 |
| AB | Map revision | Walk | 285.37 | 93.03 | 4.88 | 6.84 | 25.96 |
| AB | Map revision | Hunt | 309.21 | 136.55 | 4.40 | 5.56 | 15.39 |
| BA | Map revision | Walk | 147.63 | 20.21 | 16.74 | 30.30 | 190.53 |
| BA | Map revision | Hunt | 91.53 | 39.78 | 16.24 | 22.04 | 30.47 |
| BA | Installed 0.3.0 | Walk | 146.14 | 37.65 | 8.94 | 10.51 | 167.12 |
| BA | Installed 0.3.0 | Hunt | 153.02 | 27.00 | 9.68 | 13.51 | 170.66 |

The `*-map/` folders and `map-during-unplug-summary.json` retain all eight native measurements. `power-during-map-ba.json` and `power-restoration.csv` document the physical power state change.

## Validation scope

Asset Factory published both near and far tree models with Blender 4.5.17, and `python3 tools/assets/cli.py validate --all` returned 61 assets with zero findings. `python3 tools/assets/cli.py registry --check`, `python3 scripts/refresh-content-catalog.py --check` and `cargo fmt --all -- --check` passed. The Linux client library check and release client build passed under the shared two-job lock. The final native tour rendered all 19 frames without a shader compilation error. The new terrain, canopy and water have pending matched Windows and WebGL2 visual captures. [Desktop correspondence](../ui/DESKTOP-UI-CONTRACT.md)

The durable Linux archive is `/data/tbg-origins-beta-builds/humanoid-refinement-evidence/worldlookdev-final`. Under `work-front/`, `installed-tour/` and `graphics-tour/` contain the 38 original PNGs, `draw/` contains the submitted-command samples, and `creature-saddle-orm.json` supplies the UV-footprint measurements. The integrated screenshot originals are in `integrated-tour/`. Each timed run has `walk-profile.json`, `farm-profile.json`, a six-peer `aoi.json`, build and asset digests, read-only CPU/GPU samples and confirmation that the temporary VPS staging directory was removed. `frozen-lookdev.json` records the integrated catalog and environment input hashes.
