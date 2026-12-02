# Frontier Homesteads release evidence

**2 December 2026 · `origins-v0.3.0` · `eadfa301`**. On the Linux reference, seven concurrent sessions produced **303.54 FPS average and 123.42 FPS 1% low** on the Outpost walk and **264.60 FPS average and 130.24 FPS 1% low** during the hunt. Both 15-second windows exceeded the 120 FPS average and 95 FPS 1% low targets. The slowest individual frames were 16.68 ms and 12.53 ms respectively.

## Linux performance

The release client used Vulkan on an NVIDIA GeForce RTX 4060 Laptop GPU, driver 595.104.02, with a 1920 × 1080 game viewport and VSync off. Each run started sampling five seconds after scene readiness. The walk followed the Outpost route with camera orbit. The hunt followed a target and engaged it using normal player orders with orbit disabled. Both runs included the rendered client and six independent WebSocket clients on the isolated server. The six witnesses each received 412 snapshots with the additional mounted player in view across the final fixture and recorded nine distinct shooting or combined attack actions. [Profile fixture](../../scripts/origins-frontier-profile.sh) · [Scripted route and targeting](../../crates/tbg-world-client/src/game/profiling.rs)

| Run | Measured seconds | Frames | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms | Frames over 16.7 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Walk, baseline | 15.01 | 3,447 | 229.71 | 4.35 | 7.39 | 9.04 | 93.37 | 15.72 | 0 |
| Walk, Homesteads | 15.00 | 4,554 | 303.54 | 3.29 | 4.42 | 5.98 | 123.42 | 16.68 | 0 |
| Hunt, baseline | 15.00 | 3,138 | 209.18 | 4.78 | 8.23 | 14.26 | 64.89 | 16.85 | 2 |
| Hunt, Homesteads | 15.00 | 3,970 | 264.60 | 3.78 | 5.10 | 6.54 | 130.24 | 12.53 | 0 |

The values come from the native profiler's `frames` summaries in `before/profile` and `after/final-profile`. Mean frame time is 1,000 divided by the reported mean FPS. The client uses nearest-rank frame-time percentiles and averages the slowest integer 1% of frames to calculate its FPS low. Each row covers one run. [Metric definitions](../../crates/tbg-world-client/src/diagnostics.rs)

| Run | ECS entities | Mesh entities | Prepared textures | Texture descriptor bytes | Main update P95 / P99, ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Walk, baseline | 3,333 | 1,553 | 119 | 151,386,648 | 6.34 / 7.67 |
| Walk, Homesteads | 3,738 | 1,767 | 136 | 192,289,680 | 3.69 / 5.19 |
| Hunt, baseline | 3,335 | 1,555 | 122 | 152,173,080 | 6.98 / 10.25 |
| Hunt, Homesteads | 3,738 | 1,767 | 141 | 195,173,264 | 4.30 / 5.44 |

Mesh entity counts include hidden pool members. Texture descriptor bytes cover prepared image assets with known layouts. The final client reuses rig and animation buffers, pools shot effects, decodes native combat audio on a worker and updates species labels when their displayed values change. The benchmarks measure these changes together. The performance display ran without a PulseAudio output device. A separate Linux run captured 20.46 seconds of 48 kHz stereo game audio on a private virtual sink. The strongest continuous four seconds measured −13.26 dBFS RMS and −1.10 dBFS peak with zero clipped samples. This measurement covers the mixed output. Per-cue onset and cross-device timing remain open.

### Official Linux package

The installed public artifact was measured independently against its bundled server and the same six peers on the isolated VPS. Both 1920 × 1080 Vulkan windows ran for 15 seconds and observed 3,738 entities and 1,767 mesh entities. The six observers each saw 413 snapshots with the additional mounted player in view. All 331 package files passed SHA-256 verification.

| Installed scene | Mean FPS | Mean frame, ms | P95, ms | P99, ms | 1% low FPS | Maximum, ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Outpost walk | 316.45 | 3.16 | 4.24 | 5.16 | 175.16 | 7.30 |
| Hunt | 304.87 | 3.28 | 4.20 | 5.08 | 162.69 | 15.25 |

### Submitted draw commands

A separate eight-second instrumented Outpost walk used the integrated geometry captured before the final audio and HUD scheduling changes. Across 182 measured presents (139–320), the Vulkan wrapper counted **53 median, 58 P95 and 58 maximum submitted draw commands**, with a minimum of 51 and zero tracking-table overflows. Indexed indirect-count commands can launch several draws. This separate fixture had 3,113 ECS entities and 1,743 mesh entities, and its timing includes instrumentation. The seven-session rows above come from uninstrumented release runs.

## Four matched views

The previews pair full gameplay frames from the same Linux tour stops before and after the graphical overhaul. Each capture was originally 1920 × 1080. Independent runs place moving wildlife and riders at slightly different points in their animation.

| Tour frame | Visible change | Side-by-side screenshot |
| --- | --- | --- |
| 01 · Outpost plaza | The dirt apron blends into the grass along the fork and around the sign. The crest, map and local selection ring keep their positions. | [Plaza](media/homesteads/outpost-plaza.webp) |
| 03 · Mount Stable | Branches and gaps between the crowns are visible through the stable backdrop. The stable roof and approach sit behind the seven-choice panel. The open panel obscures the centre of the building. | [Mount Stable](media/homesteads/mount-stable.webp) |
| 15 · Outer Forest lagoon | The lagoon has a darker centre with a broken bright edge. Through the haze, the crowns show smaller leaf clusters and branching silhouettes. | [Lagoon and forest](media/homesteads/forest-lagoon.webp) |
| 04 · Mounted explorer | The side view shows the explorer, equipped blunderbuss and saddle on the red Carnotaurus against the timber shelter. The tree line and the softer join between the path and grass are visible behind and beneath the mount. | [Mounted close-up](media/homesteads/mounted-rider.webp) |

The terrain shares six blended layers with height, normal and roughness data. A single 2,048 px directional shadow cascade covers 36 m around the camera. Hemispherical sky fill, wind on foliage, a dithered 28–35 m tree LOD transition and crossed waves with depth-coloured water run in the shared presentation code. Equipment and bodies use their authored colour, normal and packed material maps. These stills cover the listed viewpoints. Wind speed, LOD transitions during travel and precise cross-platform colour and pose matching require motion captures on the remaining targets.

## First character and farm

**Registration.** Chromium on Linux displayed Portuguese at 1280 × 720 and English at 1920 × 1080. The user selected and registered the Soldier with a personal key, signed out and signed back in with the same appearance. The isolated VPS completed 27 HTTP and WebSocket checks across email and key enrollment, first connection, account recovery, independent observation of the Adventurer appearance, key rotation and revocation. A revoked key received HTTP 401. [Portuguese portal](media/farmers/signup-pt-1280.webp) · [English portal](media/farmers/signup-en-1920.webp) · [Registration evidence](FARM-ART-AND-SIGNUP.md)

**Farm.** The Linux field captures showed Iara, Bento and Rosa and their interaction panels. Across the isolated server fixture, the three workers visited 77, 39 and 69 distinct positions respectively and all entered their work action. Iara supplied two fibres. Bento accepted both in exchange for one herb. A repeated request returned the original receipt. Reconnection preserved the herb, and an independent observer's bag stayed empty. Rosa's routine and panel were observed. Her barter offer was not exercised in this fixture. The final Linux captures show the revised material names and stack quantities. [Bento’s in-game trade offer](media/homesteads/barter.webp) [Worker portraits](media/farmers/farmers-studio.webp) · [Trade and migration evidence](OUTPOST-FARMER-TRADE.md)

## Coverage and raw evidence

The archive on the Linux reference host is `/data/tbg-origins-beta-builds/homesteads-verification-eadfa301`. Relative paths below identify the files used for each conclusion.

| Evidence | Files below the archive root |
| --- | --- |
| Seven-session timing | `before/profile/{walk,farm}-profile.json`, `after/final-profile/{walk,farm}-profile.json`, with the corresponding `aoi.json`, renderer logs and window geometry |
| Installed package timing | `after/installed-profile/{walk,farm}-profile.json`, `aoi.json` and window geometry |
| Draw probe | `after/draw/draw-summary.json`, `after/draw/draws.csv`, `after/draw/render.json` |
| Full-size visual comparison | `{before,after}/frames/`, tour frames 01, 03, 15 and 04 |
| Accounts and farm | `after/accounts/accounts.json`, `after/farmers-vps/farmers.json`, `after/final-farm-panels/{01-iara,02-bento,03-rosa}.png` |

The release client library passed 57 native tests. The WebAssembly client binary check completed with warnings. Chromium covered the HTML account portal. Matching Windows game captures and WebGL2 in-game rendering, movement, audio and frame-time comparisons remain pending. [Desktop visual correspondence](../ui/DESKTOP-UI-CONTRACT.md)
