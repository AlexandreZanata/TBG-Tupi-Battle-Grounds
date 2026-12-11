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
