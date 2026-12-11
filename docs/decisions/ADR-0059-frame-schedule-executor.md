# ADR-0059: Frame schedules run on the single-threaded executor

- **Status:** Proposed with the Ultra multiplayer fluidity work (owner brief of 2026-12-06,
  "Maximum Performance & Multiplayer Fluidity"). Nothing is deployed.
- **Date:** 2026-12-06
- **Scope:** Native client only. No gameplay, wire, server, asset or render output change.
- **Evidence:** [Ultra multiplayer fluidity](../perf/evidence/ULTRA-MULTIPLAYER-FLUIDITY-2026-12-06.md).

## Context

The main world's update set the frame interval: across Explorer City captures the correlation
between one frame's update time and the next frame interval was 0.82 to 0.91. That update had a
median near 5 ms and a 99th percentile near 13.5 ms on Low, High and Ultra alike. The slow
updates were not the 20 Hz fixed steps or the frames that received a snapshot: frames with
neither had the same tail (95th percentile 9.3 to 10.3 ms against 10.1 to 10.4 ms overall).

The per-system trace (`--features system-trace`) showed no heavy system. The main world ran
about 170 systems a frame whose times added up to 6.3 ms, and the schedule took 6.9 ms of wall
time, so dispatching them to the task pool bought nothing. The render world's 117 systems
before the render graph added up to 3.7 ms and took 3.3 ms. The eight task-pool threads made
54,000 to 65,000 voluntary context switches a second, about 600 a frame, and a third of their
samples were in `park`. In a slow frame every system of both worlds was 1.5 to 2 times slower
at once.

Bevy's multithreaded executor spawns each system as a task and is woken again when it ends.
With hundreds of systems that take microseconds, the frame waits on wake-ups, and it waits
longest when the other world or another process keeps the pool busy. The reference machine is a
desktop in use: its load average was 4 to 14 during every capture.

## Decision

1. **The main world's schedules run on `SingleThreadedExecutor`.** The systems are the same and
   keep their ordering constraints. They run in order on the main thread.
2. **`ExtractSchedule` and `Render` do too.** The render world's extraction, preparation and
   queueing systems run in order on the thread that owns that world for the phase.
3. **Camera render schedules keep the multithreaded executor.** `RenderGraph`, `Core3d` and the
   other camera schedules record independent passes in parallel. On native desktop, shared
   point and spot shadow roots run their ordered preprocessing and draw passes in the short
   `SharedShadowPasses` schedule on the render thread. Directional cascades still use `Core3d`.
   See [auxiliary shadow scheduling](../perf/evidence/AUXILIARY-SHADOWS-2026-12-10.md).
4. **Parallel iteration inside a system is unchanged.** Transform propagation, visibility,
   animation and rider IK still fan out on the task pool.
5. **`TBG_MULTITHREADED_SCHEDULES` keeps Bevy's default**, as a diagnostic switch to compare the
   two on one build.
6. **The vendored `bevy_pbr` scans for changed material instances sequentially.** Ten material
   types each iterated in parallel twice a frame over filters that match nothing on almost
   every frame (`third_party/bevy_pbr/ORIGINS-PATCH.md`).

`crates/tbg-world-client/src/perf/executor.rs` holds decisions 1, 2, 3 and 5.

## Consequences

- Interleaved captures, one build, Explorer City on Ultra at 1080p, two rounds each. Update time
  in ms, median / 99th percentile:

  | Scene | Multithreaded | Main only | Main and extract | Main, extract and `Render` |
  |-------|---------------|-----------|------------------|----------------------------|
  | Alone, round 1 | 4.33 / 9.98 | 3.31 / 5.96 | 3.29 / 5.50 | 3.24 / 6.94 |
  | Alone, round 2 | 5.81 / 12.50 | 4.06 / 8.08 | 3.87 / 8.07 | 3.65 / 7.82 |
  | 25 players, round 1 | 6.46 / 12.70 | not run | 5.22 / 10.78 | 5.21 / 10.83 |
  | 25 players, round 2 | 7.93 / 19.46 | not run | 5.32 / 12.06 | 5.08 / 12.61 |

  With 25 players the frame rate was 86.7 and 77.5 FPS multithreaded, 81.6 and 80.6 with the main
  world and extraction in order, and 84.1 and 84.8 with `Render` in order as well. The last
  configuration was the steadiest under changing host load and is the one adopted.
- On the capture display the median frame time does not move: the render thread bounds it there
  (see the evidence). The gain is the update's median and tail, which bound the frame wherever
  the render thread is not the limit. Against `3fdd13f7`, alone in the city, frames over
  16.7 ms fell from 77 and 41 to 10 and 23 in 30 s; with 25 players the frame rate did not
  change beyond the spread between rounds.
- Systems with no ordering between them now run in one fixed order instead of whichever thread
  is free first. Any order was already valid.
- A schedule that later gains a few long, independent systems should get the multithreaded
  executor back for that schedule alone, with a measurement.
- The browser build is unaffected: it has no multithreaded executor.

## Rejected

- **A smaller or larger task pool.** The cost is the hand-off per system, not the thread count.
- **Pinning threads or raising their priority.** That moves the problem to the operating system
  and to the player's other programs.
- **The main world alone.** It gave most of the update gain, but the `Render` schedule kept
  queueing behind the pool and the frame rate with a crowd stayed lower and less steady.
