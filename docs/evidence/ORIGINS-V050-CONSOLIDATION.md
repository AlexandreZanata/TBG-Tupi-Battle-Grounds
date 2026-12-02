# Origins 0.5.0 integration evidence

The local integration branch starts at `977f0ecc` and preserves the 0.4.1
combat timing, arsenal slots, three survivor bodies, and Homesteads. The
environment merge is `471e1149`. The four wildlife GLBs were selected from
`c58de12f`, and the rigged anatomical Raptor study comes from `a3fb5b41`.
The atlas and motion captures used `1c8d7aa4`. The optimized Linux
package contains `18735a13` and the same asset registry revision 279
with 70 assets. The package's full file manifest and
the compressed archive both passed their SHA-256 checks.

## Anatomy, tack, and motion

The forest, ochre, and slate Raptor bodies have 8,798 triangles and the same
28-joint hierarchy, seven clips, and rider/saddle nodes. Their sizes are
15,765,480, 16,005,236, and 16,371,064 bytes. The Blender sources, Cycles
renders, extracted texture maps, and measurement data are in the local
candidate's evidence directory.

The leg audit used skinned Blender mesh vertices and a geometric replica
of the client IK correction. It measured three human appearances across
five mount forms, 32 samples per combination, with each side checked
independently in idle, walk, run, strike, and low strike. Earlier geometry
and the previous solver intersected the Raptor and Carnotaurus flanks.
The final 960 side-pose samples had zero mesh penetrations and a minimum
clearance of 11.71 mm. The final audit used the exported saddle assets,
including the adult and Alpha Raptor fits. This is sampled offline
geometry. The native witness separately exercised the normal controls.

The native package ran a mounted advance, opposite steering after a short
release, a stop, a dismount, and on-foot movement and stopping. The mount
stopped in the same location across two snapshots after the settling wait,
and the on-foot player moved 264 cm before its stop. The runtime selected
the RTX 4060 Laptop GPU with Vulkan and loaded the complete asset registry.

## World travel and combat

A disposable PostgreSQL and real game WebSocket completed all six directed
traversals `1→2→3→4→3→2→1`. Each crossing had a Pending notice, a new
snapshot epoch, and an arrival in the intended spawn pad. The catalog
preserves the two existing region IDs and the previous gameplay content
ordinals.

The 1920 × 1080 Linux client reached the Ancient Highlands after a single
atlas click, finishing 25.3 cm from the selected coordinate. The same run
proved minimap input, WASD cancellation, and no attack intent emitted by
map clicks. The scene, route, minimap, and all four region selections
were captured through the actual game window on a private display.

The optimized Linux package was then used for habitat and combat images
in the two new biomes. Each shot used the standard crossbow input and
was confirmed by the server. Megatherium went from 390 to 382 HP in
the Ancient Highlands, and Irritator went from 190 to 182 HP in the
River Basin.

The same live fixture awarded 714 XP over Irritator, Irritator Alpha,
Megatherium, and Megatherium Alpha. A second player defeated the Terror
Bird and Terror Bird Alpha at the existing roost for 243 XP. The native client and wire runs
exercise the authoritative combat state. The separate economic engine
test settles the four loot tables, verifies both guaranteed Alpha
trophies, and replays each kill without minting twice. The current world WebSocket path grants XP. Delivering material awards
to durable inventory requires the pending settlement bridge.

## Validation

- `python3 tools/assets/cli.py validate --all` and `registry --check`
  completed with zero findings for 70 registered assets. Nine terrain
  tests, eleven GLB tests, and ten registry tests passed.
- `cargo test --locked --offline --release` passed 70 core tests,
  33 server tests in disposable PostgreSQL fixtures, 71 client library
  tests in the final build, five AF01 registry tests, and the focused
  economy test. The existing ignored account test remained ignored.
- `cargo fmt --check`, `git diff --check`, and
  `python3 scripts/refresh-content-catalog.py --check` passed. Rust
  commands used the shared nonblocking validation lock and two jobs.
- Real scene correspondence is established for the listed Linux samples.
  Windows and desktop WebGL2 remain Pending.
- Anatomical work on additional creature families is gated on review of
  the Raptor visual standard.

## Frame pacing and texture residency

The same RTX 4060 Laptop GPU ran 15-second samples after a five-second
warm-up in 1920 × 1080 Vulkan with VSync off. Each run used six online
peers in a disposable PostgreSQL fixture and a private Xwayland display.
The 0.4.1 package is the baseline. Descriptor memory covers GPU image
assets observed by the profiler.

| Scenario | 0.4.1 mean / 1% low FPS | 0.5.0 mean / 1% low FPS | 0.4.1 / 0.5.0 texture MiB |
| --- | ---: | ---: | ---: |
| Settlement traversal | 228.14 / 81.45 | 215.75 / 93.69 | 184.13 / 448.38 |
| Automatic hunt | 245.24 / 112.67 | 192.18 / 87.47 | 184.88 / 451.13 |

The terrain loader retains the 1024 px layers and releases the stacked
inputs after preparing the shader's three GPU arrays. This removed 72 MiB
from each 0.5.0 sample compared with the pre-optimization candidate.
These runs measure the specified scenes and device. The new art still
uses more texture memory than 0.4.1, and the mean frame rate is lower in
both scenarios.
