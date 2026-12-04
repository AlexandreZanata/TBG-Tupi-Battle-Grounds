# GFX00–GFX12 native evidence

[Graphics roadmap](../GRAPHICS-SCALABILITY.md) · [Rendering correspondence](../../ui/DESKTOP-UI-CONTRACT.md)

## Captures and focused checks

- `cargo build --offline --locked --release -p tbg-world-client --bin tbg-world-client` passed on Linux. The measured candidate was built from `2c10403f`.
- `cargo test --offline --locked -p tbg-world-client --lib` passed with the
  filters `diagnostics::tests` (3), `profile::observations::tests` (2),
  `game::settings` (6), `scenery::statics::tests` (2) and `display::tests` (1).
  Each filter ran under the shared two-job host lock.
- `cargo fmt -p tbg-world-client -- --check`, `git diff --check` and
  `ruff check scripts/origins-performance-lab.py scripts/origins_performance_report.py scripts/origins-private-display.py` passed.
- The laboratory enumerates six scenarios. Its comparison test rejected
  software presentation for timing and exported asset and ECS metrics
  in diagnostic mode. A self-comparison of a captured sample produced
  zero differences.
- The native client opened the graphics settings in a private 1280×720
  Xvfb session. Pointer input selected all four presets. The English run
  saved Extra-High, VSync Off, 90 FPS and the background cap, and preserved
  the explorer, language and camera settings. [Portuguese](graphics-scalability/settings-pt-br.jpg) · [English](graphics-scalability/settings-en-us.jpg)

## Baseline resolved in the isolated compositor

The release client from `4eca1ce2` used native 1920×1080, High, requested
VSync off and a fresh local PostgreSQL fixture. The player held still near
the assembly hearth in Explorer City with virtual time starting at 20:30.
The client rendered on the RTX 4060 Laptop GPU, Vulkan driver `595.104.02`,
while the private Sway compositor used the Intel render node at 144 Hz.
The workload had a five-second warm-up and a 20-second capture.

| Baseline observation | Result |
| --- | ---: |
| Mean FPS / 1% low | 173.96 / 100.00 |
| Frame time p50 / p95 / p99 | 5.63 / 6.77 / 8.28 ms |
| Main-world update p50 / p95 | 3.08 / 4.18 ms |
| Frames | 3,480 |
| ECS entities / mesh entities | 8,131 / 5,228 |
| GPU image descriptors | 1,553,657,844 bytes across 645 images |

The private Sway run with software fallback measured 18.13 FPS and is a
presentation diagnostic. The isolated accelerated result still misses the
120 FPS 1% low target. A reference window before private-display validation
used a different presentation path and is outside this comparison.

## Matched City comparison

The laboratory alternated three baseline and three candidate release
clients at native 1920×1080, High and requested VSync off. Each client
used TAA in the same stationary City case with the same clock anchor,
seed, character position, content, asset manifest, and local debug server
binary. The five-second warm-up matches the old client. Each capture ran
20 seconds with no discarded samples. The private compositor used Intel
hardware acceleration and the game used NVIDIA Vulkan in every run.

| Observation | Baseline median | Candidate median |
| --- | ---: | ---: |
| Mean FPS | 141.27 | 121.94 |
| 1% low FPS | 58.41 | 56.99 |
| Frame time p95 | 10.78 ms | 11.35 ms |
| Frame time p99.9 | 20.90 ms | 20.84 ms |
| Mesh entities | 5,228 | 5,228 |
| GPU image descriptors | 1,553,657,844 bytes | 1,513,112,988 bytes |
| Images counted by descriptor probe | 645 | 583 |

The candidate consistently reduced the texture descriptor total by
40,544,856 bytes (38.67 MiB) with the same mesh-entity count. The 25 additional
ECS entities include the new graphics controls. The candidate had a lower
median frame rate and a higher p95 in this comparison. The run ranges
overlap, and profiling instrumentation changed across these builds. This
comparison establishes the allocation result. The frame-rate target still
requires a longer comparison with identical instrumentation and additional
hotspot isolation. Driver VRAM and draw submissions were unavailable.

[Markdown comparison](graphics-scalability/comparison.md) · [JSON](graphics-scalability/comparison.json) · [CSV](graphics-scalability/comparison.csv)

## River Basin storm scenario

The candidate completed a 15-second warm-up and 60-second stationary High
profile. The private desktop used the same accelerated presentation and
1920×1080 viewport. The fixture started at 15:00 on the eastern bank at
`(4250, 2210)` cm. At the opening conditions the shipped climate evaluator
returned 1,000‰ cloud cover, precipitation and storm strength for the
configured seed. The run recorded 11,072 frames with no discards, 184.54
mean FPS, 6.99 ms p95 and 98.64 FPS 1% low. This scenario has one candidate
sample. It carries no before/after result.

## Review follow-up checks (2026-12-04)

Run under the shared two-job host lock on Linux, release profile, in
`/data/tbg-origins-gfx-review`:

- `cargo test --release --offline --locked -p tbg-world-client --lib --
  game::settings profile:: display:: game::world_dressing scenery::statics
  photo game::scene::atmosphere game::lighting` passed (61 tests).
- `python3 -m pytest scripts/tests` passed (31 tests). On the original
  `origins_performance_report.py` the six rejection cases for mismatched
  preset, warm-up, duration, repeated captures and legacy files did not
  raise.
- `cargo fmt -p tbg-world-client -- --check`, `ruff check` and `ruff format
  --check` (line length 100) on the three scripts and `git diff --check`
  passed.

No lab capture was run in this follow-up: it set up no accelerated private
display and had no Windows host, so the before/after frame-time and
preset-switch memory effects of these changes are not measured. The earlier City result
(141.27 → 121.94 FPS median) is unchanged and its cause stays open.

## Still pending

The all-tier paired visual and performance matrix, driver-resident VRAM,
frame-cap pacing under native presentation, Windows and other hardware classes
remain open. Sustained combat, crowds, transfers and long-session thermal
and allocation measurements remain open. Manual internal render scale,
dynamic resolution, and per-effect controls need their own render and UI
validation. Existing night, cloud and fire effects use the same synchronized
Living Skies and Lunar Frontier state.
