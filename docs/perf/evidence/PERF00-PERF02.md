# PERF00–PERF02 evidence

Branch `phase/origins-beta`. Release builds of `tbg-world-client`; raw
reports in `.local/evidence/PERF/` (not committed). "Baseline" is the
build before PERF02 with the same profiler.

## Method

`--profile N` waits until the pilot and all static props are ready, warms
up 5 s, then records N seconds of real frame times with vsync off.
`--profile-orbit` turns the camera 24°/s so every direction is drawn.
Percentiles are nearest-rank; 1% low FPS is 1000 / mean of the slowest
1% of frames. GPU times come from Vulkan timestamp queries
(`RenderDiagnosticsPlugin`); "main world" is First→Last of the ECS update.

## Client, owner's laptop (real display)

| Build | Viewport | Camera | Entities | FPS | p50 | p95 | p99 | 1% low | > 8.33 ms |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline | 1280×720 window | orbit (run 1) | 4,581 | 383 | 2.30 | 4.22 | 4.90 | 176 | 4 / 9,573 |
| Baseline | 1280×720 window | orbit (run 2) | 4,581 | 370 | 2.37 | 4.35 | 5.00 | 167 | 4 / 9,256 |
| PERF02 | 1280×720 window | orbit (run 1) | 994 | 369 | 2.39 | 4.36 | 4.93 | 186 | 0 / 9,235 |
| PERF02 | 1280×720 window | orbit (run 2) | 994 | 368 | 2.41 | 4.32 | 4.92 | 187 | 0 / 9,194 |
| PERF02 | 1920×1080 fullscreen | static | 994 | 356 | 2.43 | 4.67 | 5.32 | 164 | 4 / 8,904 |
| PERF02 | 1920×1080 fullscreen | orbit | 994 | 344 | 2.42 | 5.13 | 6.51 | 137 | 7 / 8,610 |

Times are milliseconds. GPU work is 0.4 ms (720p) to 0.6 ms (1080p) per
frame; the main-world update is 1.2 ms p50 and 2.2 ms p95. The frame is
CPU-bound at about 2.4 ms. PERF02 keeps the image identical (pixel
comparison differs only in the HUD and the idle pose phase), cuts entities
4.6×, and removes every frame above the 8.33 ms budget in the matched
windowed runs.

In windowed mode some runs showed bursts of ~16.7 ms frames at varying
times (p95 up to 17 ms). They match the compositor delivering 60 Hz frame
callbacks to a tiled or unfocused window, not scene work: the same camera
path in other runs had none. Fullscreen (F11, `--fullscreen`) avoids it.

## Under Xvfb (for reference only)

Baseline p50 ≈ 24.5 ms; the Asset Lab gives ≈ 20 ms with 1 or 50 raptors,
so Xvfb's software presentation dominates and hides scene cost.

## Server, tupibg-vps (6 companion bots, 60 s)

| Metric | Value | Contract |
| --- | --- | --- |
| Tick rate | 20.0 Hz (1,201 steps) | 20 Hz |
| World step | p95 ≤ 0.1 ms, p99 ≤ 0.25 ms | p95 < 20 ms, p99 < 35 ms |
| Tick lag | p95/p99 ≤ 3 ms | — |
| Egress per player | 511 B/s (snapshots 455 B/s, max 76 B) | — |
| Ingress per player | 71 B/s | — |
| Server RSS / CPU | 6.3 MB / 2.2 % | 256 MiB warm RSS |

## Not yet measured

The online client scene, Windows and desktop web, crowds above 50 raptors,
and the server above 6 players. No capacity claim is made from these runs.
