# Ultra multiplayer fluidity (2026-12-06)

Owner brief of 2026-12-06: the game lost fluidity in multiplayer, even on Ultra on the reference
machine. This front measured where the time went, fixed what was in the game and recorded what
was not. Ultra's picture is unchanged: no resolution, texture, shadow, vegetation, view
distance, LOD or animation setting moved. Decisions: [ADR-0058](../../decisions/ADR-0058-held-direction-prediction.md)
(prediction) and [ADR-0059](../../decisions/ADR-0059-frame-schedule-executor.md) (frame schedules).

## Method

- **Machine.** i7-13620H, RTX 4060 Laptop 8 GB (driver 595.104.02, Vulkan), 32 GB, NVMe,
  Pop!_OS, on AC, Balanced power profile, GPU limit 60 W. The game is an X11 client (XWayland).
- **Builds.** Release. "Before" is `3fdd13f7` (0.9.3) plus the frame timeline alone. "After"
  is this branch.
- **Display.** A private headless Sway 1.9 output with Xwayland 24.1.13, presented by the
  RTX 4060, 1920×1080, Ultra, VSync off. The capture scripts refuse the owner's desktop
  session, so **the real COSMIC session (165 Hz panel, adaptive sync) was not measured.**
- **Scenes.** `scripts/origins-fluidity-lab.py run`: a disposable local PostgreSQL, the
  authority, optional loadtest bots and a loopback relay that delays and bunches traffic, then
  one client with a scripted walk. Windows are the last 30 s after loading. No public service
  was used.
- **Instruments.** `TBG_FRAME_TIMELINE` writes one row per frame (interval, update time,
  snapshots, prediction corrections, drawn positions). `--features system-trace` with
  `TBG_SYSTEM_TRACE` gives per-system wall time. `origins-fluidity-lab.py report` computes the
  tables below.
- **Host.** A desktop in use, with other fronts building and rendering. Builds were compared
  in interleaved runs, two or three rounds. The runs reported had a load average of 4 to 8
  and the GPU to themselves. Five runs that shared the machine with another front's Blender
  job are listed apart. During captures the CPU package reached 92 to 97 °C and the GPU 83 to
  87 °C. The CPU's thermal throttle counter advanced in a third or more of the seconds, and
  frame times in those seconds did not differ from the rest.

## Findings, largest first

### 1. The GPU was held in a software power cap (environment)

From 2026-12-04 16:46 the driver reported `SW Power Cap: Active` and `SW Thermal Slowdown:
Active` without pause, 43.6 h by the time it was found, at idle and at 57 °C. One build, one
scene:

| GPU state | FPS | Frame p50 ms | GPU passes ms | GPU power | GPU clock |
|---|---|---|---|---|---|
| Capped | 45.7 | 20.91 | 11.51 | 21 W | 780 MHz |
| After restarting `nvidia-powerd` | 90.8 | 10.39 | 4.02 | 59.7 W | 2,305 MHz |

The owner authorized the restart. This is machine state, not game code, and it can return.

### 2. The local character lurched (game, fixed)

The authority integrates the held steering direction once per 50 ms tick (C011-I02). The client
predicted one step per intent it had sent, gated its samples by wall-clock buckets and eased
the picture from whenever the fixed update happened to run. Bunched or late intents produced
pairs of one-step corrections (11 to 15 cm), and the picture alternately held and hurried even
with none. The third-person camera is rigid to the character, so the whole view moved with it.

"Speed variation" is the coefficient of variation of the local character's drawn speed from
frame to frame while walking; steady motion is near zero. One value per round:

| Link | Corrections per second, before | after | Speed variation, before | after |
|---|---|---|---|---|
| Loopback, alone | 0.00, 0.17 | 0.00, 0.17 | 16.5 %, 15.6 % | 3.1 %, 3.4 % |
| 25 ms delay, 0 to 30 ms jitter | 0.67, 5.00, 0.07 | 0.27, 0.23 | 19.9 %, 40.5 %, 16.3 % | 4.4 %, 4.3 % |
| Loopback, 25 players in view | 2.47, 2.43 | 0.00, 0.13 | 31.2 %, 35.0 % | 3.0 %, 3.3 % |

With the GPU capped (46 FPS) the old client corrected 0.80 times a second on loopback and 4.90
with jitter. The corrections that remain happen at a turn of the scripted walk that the
authority applies one tick away from the expected tick. They are one step and fade over 250 ms.
Input delay is unchanged (one fixed step of blending, as before), and so are the wire, the
intent cadence and the server.

Remote players and creatures keep the 200 ms interpolation. In every run snapshots arrived 9.9
times a second with a 95th-percentile gap of 109 to 137 ms, and no frame found the
interpolation buffer empty. The lab now follows one moving remote entity; the only ones moving
in these scenes were creatures, which change pace by design, so their 9 to 17 % speed variation
is recorded and not judged.

### 3. The main world's update had a long tail (game, fixed)

The update set the frame interval (correlation 0.82 to 0.91 with the next interval) with a
median near 5 ms and a 99th percentile near 13.5 ms on Low, High and Ultra alike. No system was
heavy: about 170 systems a frame added up to 6.3 ms and the schedule took 6.9 ms of wall time.
The task pool made 54,000 to 65,000 voluntary context switches a second. Bevy's multithreaded
executor hands every system to the pool, and the frame waited on those hand-offs, longest when
the host was busy. The frame schedules now run in order on the thread that owns them, and the
vendored `bevy_pbr` no longer fans out twenty empty scans a frame. The render graph and parallel
iteration inside systems are unchanged. Update time, median / 99th percentile in ms:

| Scene | Before | After |
|---|---|---|
| Explorer City, alone | 5.43 / 15.00, 5.46 / 12.50 | 3.35 / 7.16, 3.18 / 8.51 |
| Explorer City, jittered link | 6.01 / 15.32, 5.67 / 13.88, 5.48 / 13.22 | 3.14 / 10.12, 3.28 / 9.45 |
| Explorer City, 25 players | 7.71 / 18.01, 8.86 / 19.59 | 5.88 / 15.94, 5.68 / 13.81 |
| Outer Forest, alone | 6.28 / 14.75, 5.05 / 12.78 | 3.39 / 8.93, 3.10 / 8.81 |

### 4. On this display the render thread bounds the frame (not fixed)

With the update shorter, the frame interval on the capture display is the render thread: about
3.3 ms of work and about 4.9 ms inside `vkQueuePresentKHR` on Ultra (66.5 % of the thread's
samples). The wait follows the GPU's pass time: Low (1.89 ms of GPU passes) has a frame floor of
5.0 to 5.5 ms, Ultra (4.0 to 4.3 ms) of 8.0 to 8.5 ms. Sway 1.9 does not offer explicit
synchronization (`wp_linux_drm_syncobj_manager_v1`); the owner's COSMIC session does, so the
driver may not wait there. That is a hypothesis until a capture runs on the real session.

### 5. The loadtest could not join main (tooling, fixed)

The bots rejected three server messages added since the bench was written, so no crowd could be
measured on `3fdd13f7`. `tbg-world-loadtest` now ignores them, as it does other messages a bot
does not steer by.

## Before and after

Ultra, 1920×1080, VSync off, capture display, 30 s. Frame times in ms, one value per round.

| Scene | Build | FPS | p50 | p95 | p99 | 1 % low | 0.1 % low | Frames > 16.7 ms | > 33.3 ms |
|---|---|---|---|---|---|---|---|---|---|
| City, alone | before | 89.2, 89.6 | 10.65, 10.70 | 15.27, 15.09 | 19.29, 17.38 | 46.4, 53.4 | 39.9, 46.4 | 77, 41 | 0, 0 |
| | after | 94.7, 95.4 | 10.31, 10.02 | 12.90, 13.74 | 14.94, 16.51 | 60.4, 56.0 | 45.2, 46.8 | 10, 23 | 0, 0 |
| City, jittered link | before | 85.7, 87.9, 88.8 | 11.00, 10.67, 10.63 | 16.98, 16.13, 15.94 | 19.56, 18.77, 18.06 | 47.5, 50.0, 52.2 | 42.1, 44.6, 46.6 | 145, 101, 87 | 0, 0, 0 |
| | after | 94.3, 93.7 | 10.09, 10.11 | 14.15, 14.28 | 18.29, 17.40 | 50.8, 53.9 | 43.8, 46.8 | 60, 41 | 0, 0 |
| City, 25 players | before | 79.7, 75.4 | 12.04, 12.41 | 16.60, 19.43 | 20.38, 22.74 | 42.9, 40.4 | 34.5, 33.4 | 112, 322 | 0, 0 |
| | after | 80.9, 82.1 | 11.65, 11.64 | 16.97, 15.94 | 20.85, 18.88 | 44.2, 49.3 | 35.5, 43.9 | 140, 87 | 0, 0 |
| Forest, alone | before | 98.7, 107.7 | 9.56, 8.61 | 15.37, 13.57 | 18.11, 16.46 | 50.3, 56.2 | 31.8, 47.5 | 71, 26 | 1, 0 |
| | after | 110.6, 114.5 | 8.43, 8.15 | 12.82, 12.12 | 15.78, 15.61 | 58.3, 58.1 | 48.3, 49.3 | 15, 16 | 0, 0 |

Reading it:

- Alone, the tail shortened (frames over 16.7 ms: 77 and 41 down to 10 and 23 in the city) and
  the average rose 6 % in the city and 9 % in the forest. The median barely moves because the
  render thread bounds it here (finding 4).
- With 25 players the average rose from 78 to 81 FPS, inside the spread between rounds. What
  changed in that scene is the motion (finding 2).
- **The owner's targets are not met on this display:** 95 FPS in the city and 112 in the
  forest against 120, p95 12.1 to 14.3 ms against 8.33 ms. No frame of the after build exceeded
  33.3 ms in these runs.

One more city pair asked for VSync (`TBG_PROFILE_VSYNC`). The headless output does not pace
presentation, so it measured the same thing: 85.4 FPS and 162 frames over 16.7 ms before, 93.9
and 46 after. Pacing against a real refresh needs the real session.

Runs that shared the machine with another front's Blender job, not comparable with the table:

| Run | What it shared | FPS | Frames > 33.3 ms |
|---|---|---|---|
| Forest, before | CPU at load 18, GPU at 99 % | 57.0 | 207 |
| Forest, after | CPU at load 23, GPU at 99 % | 66.1 | 24 |
| City, jittered, after | the start of that render | 70.2 | 28 |
| City, 25 players, after | GPU, 2.6 GiB of VRAM taken | 72.1 | 0 |
| City, 25 players, before | GPU, 0.8 GiB of VRAM taken | 57.2 | 206 |

## Long session

Ten minutes in Explorer City on Ultra with the scripted walk and eight wandering companion
bots, this branch, one run. Minutes 2 to 4 shared the machine with another front's Blender
render (load 16, 0.8 GiB of VRAM taken).

| Minute | FPS | p50 ms | p99 ms | Frames > 16.7 ms | > 33.3 ms |
|---|---|---|---|---|---|
| 1 | 97.5 | 10.07 | 13.96 | 16 | 0 |
| 2 to 4, shared | 58.8 to 75.0 | 10.42 to 13.16 | 37.74 to 44.06 | 873 to 1,490 | 92 to 149 |
| 5 | 98.3 | 9.58 | 17.25 | 87 | 0 |
| 6 | 103.4 | 9.13 | 16.04 | 38 | 0 |
| 7 | 102.0 | 9.15 | 17.52 | 104 | 0 |
| 8 | 103.4 | 9.06 | 16.76 | 65 | 0 |
| 9 | 103.2 | 9.00 | 17.17 | 91 | 0 |
| 10 | 103.4 | 8.93 | 17.26 | 88 | 0 |

Nothing degrades: the last minute is as fast as the first. The client's resident memory was
3,009 MiB for the first two minutes and 2,172 to 2,179 MiB from minute 4 to the end. VRAM in
use was 2,734 to 2,744 MiB whenever the GPU was not shared. The prediction corrected twice in
the ten minutes and the local speed variation was 3.0 %. The server stepped 50,536 ticks with
none delayed: world step p99 at most 1.5 ms, maximum 7.8 ms.

## The picture is the same

Frozen stills (`--profile-still`), Explorer City, Ultra, 1920×1080, climate pinned at 10:00.
The share of pixels that differ at all, and by more than 8 of 255 levels:

| Pair | Any difference | More than 8 levels |
|---|---|---|
| `3fdd13f7` twice (noise floor) | 3.52 % | 0.88 % |
| This branch twice | 2.76 % to 4.98 % | 0.30 % to 0.55 % |
| `3fdd13f7` against this branch | 4.99 %, 5.12 % | 0.82 %, 0.53 % |

What differs inside the floor is what the server moves between runs: creatures and the idle
rider. The first comparison showed 52 % of pixels differing by one to three levels with no bias
in any channel. A bisect put it in the capture tool, not in the changes: a build with only the
instrumentation differed the same way. The freeze step and Bevy's frame counter were not
ordered, so builds whose systems sorted differently froze one frame off the anti-aliasing
jitter phase. The step now runs after the counter, which is the phase `3fdd13f7` had.

## Server

Unchanged code. World step with 26 players in Explorer City, four runs: p50 at most 1.0 ms, p95
at most 2.0 ms, p99 at most 3.0 ms, maximum 3.04 ms, 0 delayed ticks of 4,876 per run. C024
targets: p95 under 20 ms, p99 under 35 ms at 20 Hz.

## What is left

- **The present wait** (finding 4). Measure the real session first. If it waits there too, the
  lever is to stop the render thread from blocking on presentation, which is a change to the
  renderer's frame loop and its own phase.
- **A crowd on the render thread.** 25 players add about 1.5 ms to the median frame after the
  update gain. PERF14's stop still stands: skinning math is not the lever.
- **Smaller main-world costs**, per frame alone in the city: UI traversal about 1.2 ms (649
  nodes, 498 of them hidden), visibility about 1.2 ms, transforms about 0.7 ms.
- **Upload hitches while assets stream in:** single frames near 19 ms with 7.8 ms in texture
  and mesh upload. None passed 33.3 ms in the after runs above.
- **Draw calls** were not counted here. The 2026-12-04 count was 85 a frame in this scene on
  High, and nothing in this front changes what is drawn.
- **Windows** was not measured in this front.

## Reproduce

```
scripts/origins-fluidity-lab.py run --client BIN --server BIN --loadtest BIN --out DIR \
    --scenario explorer-city --detail Ultra --seconds 30 --walk [--crowd 25] [--delay 25 --jitter 30]
scripts/origins-fluidity-lab.py report DIR...
```

`TBG_MULTITHREADED_SCHEDULES=1` keeps Bevy's executor on the same build for an A/B.
