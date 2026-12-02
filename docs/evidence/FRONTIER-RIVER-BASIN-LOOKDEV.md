# Frontier river basin look development

**Reference**. The installed Linux release is `origins-v0.3.0` (`eadfa301`). At the start of this work, `origin/main` was `9f57a92b`. Its shipped renderer, assets and content matched that release. The client example used to assert a hunting scenario had changed. The new graphics and rendering probe are in `6337b921` and `630592af`.

## What changed in the four matched views

The installed release and the integrated 64-asset catalog ran the same 19-stop native gameplay tour at 1920 × 1080. Each pair preserves the full frame. The right-side images use client SHA-256 prefix `25ad5930`. Wildlife advances independently between runs.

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

## Validation scope

Asset Factory published both near and far tree models with Blender 4.5.17, and `python3 tools/assets/cli.py validate --all` returned 61 assets with zero findings. `python3 tools/assets/cli.py registry --check`, `python3 scripts/refresh-content-catalog.py --check` and `cargo fmt --all -- --check` passed. The Linux client library check and release client build passed under the shared two-job lock. The final native tour rendered all 19 frames without a shader compilation error. The new terrain, canopy and water have pending matched Windows and WebGL2 visual captures. [Desktop correspondence](../ui/DESKTOP-UI-CONTRACT.md)

The durable Linux archive is `/data/tbg-origins-beta-builds/humanoid-refinement-evidence/worldlookdev-final`. Under `work-front/`, `installed-tour/` and `graphics-tour/` contain the 38 original PNGs, `draw/` contains the submitted-command samples, and `creature-saddle-orm.json` supplies the UV-footprint measurements. The integrated screenshot originals are in `integrated-tour/`. Each timed run has `walk-profile.json`, `farm-profile.json`, a six-peer `aoi.json`, build and asset digests, read-only CPU/GPU samples and confirmation that the temporary VPS staging directory was removed. `frozen-lookdev.json` records the integrated catalog and environment input hashes.
