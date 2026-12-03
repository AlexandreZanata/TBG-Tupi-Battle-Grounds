# Outpost terrain and ground cover

![Outpost plaza before and after the ground pass](media/terrain-ground/plaza-before-after.jpg)

Previous ground on the left and cycle 2 on the right. The comparison shows
the dirt plaza and its grass edges in the Linux client.

[Mount Stable before and after](media/terrain-ground/stable-before-after.jpg) ·
[Mounted first person before and after](media/terrain-ground/stable-first-before-after.jpg) ·
[Lodge, gate, mounted gate view and Hunting Farm](media/terrain-ground/outpost-views.jpg)

## What changed

- **Ground layers.** Generator 0.3.0 rebakes grass, forest soil and dirt
  for proposals A, B and C. Isotropic procedural fields replace the
  aligned waves behind the old dirt bands and repeated bare grass patches.
  The forest-soil wrap was repaired.
- **Paths.** The shader adds a worn grass edge, a darker packed tread,
  soft dust and texture-scale occlusion in direct light. Grass loses
  some of its green cast. The existing textures, samplers and render
  passes keep their dimensions and counts.
- **Rims.** Slower vertex-weight noise keeps the path edge above the
  one-metre mesh lattice. Seeded short tufts and wildflower drifts
  dress path shoulders and the plaza rim. The decorations stay on the
  client. The server still uses the authored obstacles.
- **Readability.** At the plaza the repeated dirt bands give way to
  irregular mottling. At the stable the worn boundary and small tufts
  read at the 13.5 m camera. The mounted first-person shots show the
  terrain close to the grass plane.

## Temporal review

The stationary Mount Stable crop is 500 × 280 pixels. The 20-second
review clip uses the final gain at 30 FPS. Contrast is applied around
the last-mip mean of each layer. The shipped gains are 1.4 for grass,
1.2 for forest soil, 1.4 for dirt and 1.0 for wet soil.

| Comparison | Inter-frame variation | Laplacian variance |
| --- | ---: | ---: |
| Previous ground | 0.288 | 1112 |
| Cycle 2 draft at unity gain | 0.140 | 588 |
| Higher gain 1.7 / 1.6, rejected in review | 0.268 | 1038 |
| Shipped gain 1.4 | 0.208 | 806 |

The final crop has roughly 28% less frame-to-frame variation than the
previous ground. Its Laplacian variance rises from 588 in the unity-gain
draft to 806. The higher gain brought variation back close to 0.288.

## Cost

The designated baseline and the cycle 2 release build ran the same Mount
Stable route at 1920 × 1080 on an RTX 4060 Laptop GPU in a private 144 Hz
Xwayland display. The measured passes alternated on AC with the recorder
disabled. The cycle 2 client was built from `1ae73011` plus the terrain
changes. The report and visual contract were carried forward onto the
current main branch.

| Pass | Mean FPS | Frame p50 | Frame p95 | Frame p99 | GPU passes | Resident images | Busy host cores |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous ground, pass 1 | 113.85 | 8.24 ms | 12.05 ms | 20.42 ms | 2.86 ms | 603.35 MiB | 7.4 |
| Cycle 2, pass 1 | 116.22 | 8.35 ms | 11.17 ms | 13.49 ms | 2.56 ms | 603.35 MiB | 8.0 |
| Previous ground, pass 2 | 111.22 | 8.63 ms | 12.01 ms | 16.61 ms | 2.58 ms | 603.35 MiB | 7.9 |
| Cycle 2, pass 2 | 100.71 | 8.97 ms | 16.59 ms | 22.19 ms | 2.63 ms | 603.35 MiB | 10.7 |

The accelerated passes used 7.4–10.7 busy host cores
against the six-core guideline. Their observed means were 112.54
and 108.47 FPS (-4.07 FPS). Mean pass p95 was
12.03 and 13.88 ms (+1.85 ms), and
mean GPU pass time changed by -0.12 ms. Every pass
reported 603.35 MiB across 172 images. The run load and GPU clocks varied,
so a controlled frame-cost comparison remains pending.

The first on-AC series ran with Mesa forced by the inherited shell.
Xwayland used software composition and two runs exceeded six busy
cores. The procedure repeated with automatic EGL selection in the
private subprocess. The initial readings are retained here for context.

| Discarded pass | Mean FPS | Frame p50 | Frame p95 | Frame p99 | GPU passes | Resident images | Busy host cores |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous ground, pass 1 | 17.30 | 51.54 ms | 88.68 ms | 109.55 ms | 13.16 ms | 603.35 MiB | 9.4 |
| Cycle 2, pass 1 | 19.77 | 49.20 ms | 59.22 ms | 79.10 ms | 12.24 ms | 603.35 MiB | 8.0 |
| Previous ground, pass 2 | 21.00 | 46.18 ms | 56.61 ms | 65.29 ms | 10.83 ms | 603.35 MiB | 5.2 |
| Cycle 2, pass 2 | 19.41 | 50.01 ms | 61.93 ms | 76.18 ms | 12.76 ms | 603.35 MiB | 5.3 |

The earlier handoff measurements on battery also used a preceding
shader variant.

## Checks

- `cargo fmt -p tbg-world-client -- --check` and `git diff --check` passed.
- `PYTHONPATH=tools/assets python3 -m unittest discover -s tools/assets/terrain/tests` passed all nine tests.
- `python3 -S tools/assets/world_surfaces/bake.py --check` passed for 71 GLBs, 69 packed tails and 233 texture chains.
- The handoff recorded three passing `world_layout` tests. The Rust changes were carried forward as provided.
- The release client built under the shared lock with two Cargo jobs. The
  final Linux capture covers the plaza, Mount Stable, lodge, east gate
  and Hunting Farm, including mounted first person at the stable and gate.

## Limits

- Wet soil in ponds and wallows retains the older field and shows diagonal
  stripes in the tile sheet. In-game wet-soil review is pending.
- Proposal B still shows repeated forest-soil moss patches in its tile
  sheet. Proposals B and C have tile-sheet evidence only.
- At 13.5 m in full sun, the dirt remains smooth with small pebbles.
  Footprint detail is outside this cycle.
- At grazing angles, first-person grass remains a flat texture among
  sparse tufts. First-person evidence covers the mounted view.
- The GPU bake can shift a few texels by one 8-bit level. The previously
  published geology bytes were restored from Git.
- Windows, desktop WebGL2 and other regions still need visual checks.
  The new look remains open for owner sign-off.
