# Startup layout and terrain evidence

The native lab used a disposable PostgreSQL authority, Vulkan on an RTX 4060
Laptop GPU and an accelerated private Sway output. The City at 20:30 was set to
clear weather, Ultra and 1280 × 720. The base application source was `4020b3ce`.
Each experiment alternated two modes in the same Release executable built with
`system-trace`. The feature changes timing overhead. The durations below compare
only runs within each experiment.

| Experiment | A1 | B1 | B2 | A2 |
| --- | ---: | ---: | ---: | ---: |
| Build three adjoining layouts | 166.199 ms | 122.435 ms | 134.765 ms | 291.475 ms |
| Terrain preparation CPU scope | 591.90 ms | 317.34 ms | 329.10 ms | 505.34 ms |

The spatial index limits the search for nearby accepted vegetation to adjacent
cells while using the original strict squared-distance comparison. Placement
checksums matched across all four runs, independently for the 8,570 City,
3,083 Beginners' City and 5,734 Outer Forest placements. The checksums included
the ordered asset IDs, raw float bits of the transform, shadow flags and
visibility ranges. Negative coordinates, cell edges and the linear reference
are also covered by the focused spacing tests.

The terrain kernel dispatches once per mip and precomputes the 256 possible
f32 sRGB decodes. It retains the existing addition order, sRGB encoding,
height/alpha, normal normalization and ORM conversion. The isolated equivalence
test generated and compared 58,720,200 mip bytes from twelve real A/B/C/STONE
textures, plus 5,592,404 bytes from the Stoneback paint texture. The native
comparison changed only the albedo conversion while preparing the arrays.
Texture formats, upload budgets and material publication order are shared.

`TBG_SYSTEM_TRACE_STARTUP=1` captured the first 120 frames alongside
`TBG_SYSTEM_TRACE=FILE`. The mode switches and placement checksums were used
only in the experiment builds. The native sample command used the fluidity
lab with `--scenario city-night --detail Ultra --size 1280x720 --seconds 5`
and fixed climate, time and adapter variables. Raw logs and the comparison
source patches are stored in the QA directory under `startup-trace-elapsed`
and `startup-terrain-trace`.

These measurements cover CPU work during world startup. Application frame
pacing and startup readiness also depend on the renderer, uploads, the
authority and shared host resources. Separate measurements found frame-tail
regressions with the earlier complete optimization build under differing host
conditions. Full-session frame-rate stability remains open.

## Ground mesh preparation with nearby solid bounds

The same region layouts were built on the RTX 4060 Laptop in the City nighttime
fixture at Ultra and 1280 × 720. Two groups of four runs reversed the order.
A Release diagnostic executable differed between arms only in the use of the
solid filter. Recordings compared only the layered ground timings shared by
all eight visits. Some visits also had an earlier painted pass.

| Group and order | Full list near chunks | Filtered near chunks |
| --- | ---: | ---: |
| A B B A | 107.551 / 148.217 ms | 128.635 / 118.436 ms |
| B A A B | 137.759 / 189.358 ms | 92.048 / 114.831 ms |
| Median | 142.988 ms | 116.633 ms |

The filtered arm reduced median measured preparation time for near chunks
by 18.4% across the three road-connected sectors. The ranges overlap.
Complete scene readiness varied from 3.06 to 5.62 seconds across all visits.
This measurement covers CPU chunk preparation. It leaves effects on whole
scene readiness and steady rendering open.

The filter keeps authored order and computes a conservative directional gap
from each solid to the actual chunk vertex bounds. Across the three regions
it reduces 3,885,800 per-vertex rectangle checks to 123,450, plus 7,280
per-chunk checks. The standalone comparison reproduced contact and painted
weights bit for bit at all 95,825 near vertices. Focused tests compare full
vertex attributes and indices in painted and layered chunks across the three
sectors and their clipped seams. The skirt uses the full solid list.
Differences in frozen native frames are comparable to repeated captures
within each arm. All eight local authorities recorded zero protocol errors.

The lab used `--scenario city-night --size 1280x720 --detail Ultra --seconds 5
--still` with time and weather fixed. The temporary `system-trace` probe
reported per-sector elapsed time and the ground material generation during
startup. The QA directory contains the raw captures and source probe under
`startup-ground-probe-timed`. The delivery source uses the filter directly.

## Height sampling for distant ground

The distant ground keeps the same dense indexing and mesh emission order.
The generator evaluates heights for visible blocks and for the adjacent
points their normals use. Across the City and two road neighbors this
selects 47,928 of the original 113,125 height samples. The focused regression
compares raw vertex attributes, including normals, and indices for the three
road cut shapes and a full grid.

The local native Release diagnostic used the same nighttime Ultra fixture.
In A/B/B/A order the first pass across all three grids took 7.132, 5.110,
4.974 and 6.745 ms. That is 6.938 versus 5.042 ms median for the height
stage. The measurements cover height computation, one part of CPU terrain
preparation. All four temporary authorities recorded zero protocol errors.
QA captures and the diagnostic source are under `startup-skirt-probe`.
The delivery source uses the same height sampling without instrumentation.
