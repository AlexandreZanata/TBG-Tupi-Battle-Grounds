# Frontier render budget

The same release-profile walking route ran on December 2, 2026, at 1920 × 1080 in an exclusive private Xvfb display with vsync disabled. Both measurements used the NVIDIA GeForce RTX 4060 Laptop GPU, driver 595.104.02, local PostgreSQL, the same texture sensor and the same Vulkan submission counter.

| Outpost walk | Before, v1.7 | Phase C, v1.9 |
| --- | ---: | ---: |
| Submitted draw commands per present, median | 41 | 44 |
| Submitted draw commands, 95th percentile | 43 | 45 |
| Submitted draw commands, maximum | 43 | 46 |
| Prepared GPU image asset textures | 108 | 119 |
| Texture descriptor bytes | 135,199,256 | 151,386,648 |
| Texture asset storage, MiB | 128.94 | 144.37 |
| Opaque 3D pass, mean output primitives after clipping | 39,821.592 | 39,436.483 |
| UI pass, mean output primitives after clipping | 495.900 | 531.733 |
| Observed entities / mesh entities | 2,619 / 1,529 | 2,709 / 1,529 |
| End-to-end FPS, mean / 1% low | 21.61 / 7.51 | 21.82 / 13.56 |
| Main-world CPU update, median / 95th percentile, ms | 3.58 / 6.51 | 3.93 / 6.76 |

The reference used the published assets, server and fixed vegetation configuration from `098c5961`, the last release before Phase A. Its client was rebuilt from that revision with only the final profiler changes. Phase C used the updated assets, server and default High vegetation setting alongside its roster, map and HUD. The measurements cover the whole release change on one path. Procedural content and server runs had independent seeds. The median grew by three draw commands and prepared texture storage grew by 15.44 MiB. An observed 1% low from one run is sensitive to stalls. [Before profile](before-profile.json) · [Phase C profile](profile.json)



## Draw commands

The Vulkan instrumentation followed primary and secondary command buffers into successful graphics queue submissions and recorded one CSV row per presentation. The last eight seconds of Phase C contain 175 presents, frames 144–318. There were 350 direct commands, 5,097 indexed commands, 350 indexed indirect commands and 1,962 indexed indirect-count commands. The per-present minimum was 44 and the mean was 44.337. Every CSV row reports zero tracking-table overflow. A single indirect-count command can expand to several GPU draws. These figures measure actual submitted API commands. [Raw submissions](submissions.csv) · [Instrumentation source](../../../tools/perf/vulkan-draw-probe.c)

The reference's last eight seconds covered 173 presents, frames 148–320, with a mean of 41.347 submitted draw commands. Its command totals were 346 direct, 4,866 indexed, 346 indexed indirect and 1,595 indexed indirect-count. The reference also reported zero tracking-table overflow. [Before submissions](before-submissions.csv)

The render-pass pipeline statistics independently count primitives leaving the clipper. The GPU reported these statistics for the opaque 3D and UI passes. Clipping may change the number of output primitives. Shadow work, transparent geometry and other passes are outside these primitive totals. The profile sampled 176 end-to-end frame intervals over 8.07 seconds after a five-second warmup. Private Xvfb presentation and the profiling shim are part of these end-to-end timings. [Raw Bevy profile](profile.json)

## Texture storage

| Prepared GPU format | Unique textures | Total mip levels | Descriptor bytes |
| --- | ---: | ---: | ---: |
| RGBA8 unorm sRGB | 74 | 83 | 94,632,464 |
| RGBA8 unorm | 44 | 62 | 56,754,168 |
| RGBA16 float | 1 | 1 | 16 |

These are the Phase C formats. The baseline had 65 sRGB RGBA8 textures, 42 linear RGBA8 textures and one RGBA16 float texture. Its descriptor totals were 83,687,952, 51,511,288 and 16 bytes respectively. [Before format breakdown](before-profile.json)

At the end of the profiling window, the render world enumerated prepared GPU images and counted each unique texture ID once. For every mip it rounded width and height up to whole format blocks, then multiplied by bytes per block, depth or array layers and sample count. Every measured format had a known block size. The total covers resident Bevy image assets. Driver allocation alignment, swapchain images, private shadow/depth targets, mesh buffers and transient engine allocations lie outside this budget. [Texture measurement source](../../../crates/tbg-world-client/src/profile/images.rs) · [Raw format breakdown](profile.json)

## Reproduction

Build the Vulkan probe using the command in its source header. In a private Linux session, prepend the resulting library directory to `LD_LIBRARY_PATH`, set `TBG_VK_DRAW_REPORT` to a writable CSV path, and run the release client with its ordinary catalog-matched local connection plus `--profile 8 --profile-walk --profile-report profile.json`. Use the NVIDIA Vulkan ICD, a 1920 × 1080 viewport and the default High setting. Compute the percentiles from command totals in the eight seconds preceding the final presentation, using CSV monotonic timestamps and nearest-rank P95. The Mesa overlay produced no valid samples on this host. [Command counter](../../../tools/perf/vulkan-draw-probe.c)
