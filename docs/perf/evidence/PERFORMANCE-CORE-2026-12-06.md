# Performance core: audit and first use of its tools (2026-12-06)

Evidence for [ADR-0060](../../decisions/ADR-0060-performance-core.md) and the
[performance rules](../RULES.md).

- **Source:** branch `perf/origins-ultra-multiplayer-fluidity`, on top of `72ecb50f`.
- **Machine:** i7-13620H, RTX 4060 Laptop (driver 595.104.02), 32 GB, Pop!_OS.
- **Display:** the lab's private headless Sway with Xwayland on the RTX 4060. The owner's real
  session was not measured.
- **Method:** `scripts/origins-fluidity-lab.py`, Explorer City unless stated, Ultra,
  1920×1080, VSync off, 30 s windows, builds alternated run by run. A run that shared the GPU
  with another front's work shows more than 2,734 MiB of VRAM in use and is marked.

## 1. Where the main world's time goes

Per-system trace of `72ecb50f`, alone and walking, mean ms per frame in the trace build
(`runs/trace2-city-solo`):

| Group | Systems | ms per frame |
| --- | --- | --- |
| The game's own systems | 87 | 0.64 |
| Engine UI | 33 | 1.11 |
| Engine visibility | 12 | 0.73 |
| Engine transforms | 3 | 0.44 |
| Engine animation | 4 | 0.36 |
| Whole `Main` schedule | | 4.96 |

No game system is heavy. What the game controls is how much the engine systems have to walk.

## 2. Write census

`TBG_WRITE_CENSUS`, standing still, entities written per frame over 300 frames. Before, on
top of the animated bones and the camera:

| Written every frame | Entities |
| --- | --- |
| `Node` and `BackgroundColor` of the health fills (`life::hud::Fill`) | 2 each |
| `Node` and `BackgroundColor` of the reload fill (`hud::crest::CooldownFill`) | 1 each |
| `Node` and `BackgroundColor` of the mount row (`life::hud::Part`) | 1 each |
| `Node` of the crest health fill, the vitals slot and the portrait | 3 |
| `Node` of the closed farm panel, roster panel and mount status panel | 3 |
| `Node` of the zone notice | 1 |
| `ImageNode` of the weapon icon | 1 |
| `Visibility` of the target and follow markers | 2 |
| `ImageNode` of the pulsing passage pin on the minimap (an animation) | 1 |

After the systems compare before they store, the census standing still lists the passage pin
alone. Walking adds only the minimap sheet (0.49 a frame) and text that changed.

Cost of `bevy_ui::layout::ui_layout_system`, trace builds alternated, walking, mean ms per
frame: 0.421 and 0.437 before, 0.369 and 0.409 after. The second "before" run and the first
"after" run shared the GPU with another front.

Release builds, alternated (`runs/q1-*`):

| Run | FPS | Frame p99 (ms) | Update median / p99 (ms) | VRAM (MiB) |
| --- | --- | --- | --- | --- |
| Alone, before, round 1 | 91.8 | 20.54 | 3.13 / 4.92 | 3,837 (shared) |
| Alone, after, round 1 | 92.9 | 19.90 | 2.91 / 4.68 | 3,829 (shared) |
| Alone, before, round 2 | 101.2 | 12.45 | 2.97 / 5.27 | 2,734 |
| Alone, after, round 2 | 101.5 | 11.85 | 2.89 / 4.63 | 2,734 |
| 25 players, before, round 1 | 89.8 | 13.70 | 4.56 / 7.64 | 2,734 |
| 25 players, after, round 1 | 81.7 | 20.83 | 4.38 / 7.15 | 3,837 (shared) |
| 25 players, before, round 2 | 88.0 | 15.72 | 4.86 / 9.83 | 2,734 |
| 25 players, after, round 2 | 88.0 | 17.09 | 4.79 / 11.14 | 2,734 |

The update's median fell by 0.08 to 0.22 ms alone. The frame rate did not change beyond the
spread between rounds: the render thread bounds the frame on this display.

Frozen stills of one scene (`--still`): the build before against itself differs in 13.33 % of
pixels (creatures the server moves); before against after differs in 9.92 % and 7.93 %, the
same floor.

## 3. Hidden UI inventory

`TBG_HIDDEN_UI` in the same scene: 711 UI nodes, 547 of them inside a subtree hidden with
`Display::None`, 164 shown. Across the engine's UI systems the trace build spends 1.00 and
1.03 ms a frame.

| Hidden subtree | Nodes |
| --- | --- |
| Settings modal | 175 |
| Full map | 102 |
| Nameplates not in use (16) | 80 |
| Map marks not in use (39) | 39 |
| Map place pins outside the window (18) | 36 |
| Roster panel | 28 |
| Mount status panel | 20 |
| Stable modal | 16 |
| Farm panel, Auto-Farm slots, target plate | 35 |

Not changed here: each panel's systems assume its nodes exist, and each conversion needs its
own check of the open panel (rule F8, ADR-0060).

## 4. Thin LTO and one codegen unit a crate

The workspace sets no build profile. The same tree was built with
`CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` and alternated with the
default build (`runs/l1-*`):

| Scene | Default, FPS | LTO, FPS | Default, update median (ms) | LTO, update median (ms) |
| --- | --- | --- | --- | --- |
| City alone | 99.0, 97.7 | 102.9, 95.6 | 3.07, 3.09 | 2.66, 3.14 |
| Outer Forest alone | 122.9, 113.7 | 125.9, 125.8 | 2.77, 3.21 | 2.60, 2.63 |
| City, 25 players, round 1 | 88.2 | 85.2 | 4.87 | 5.15 |

Round 2 with 25 players shared the GPU in both runs (60.2 and 49.7 FPS, 3,559 and 3,531 MiB)
and is not judged. The clean build took 18 min 58 s with two jobs and the unstripped binary
fell from 189 MB to 126 MB. No gain beyond the spread between rounds: not adopted.

## 5. Frame rules check

`python3 scripts/check-frame-rules.py` passes on this tree with 30 listed exceptions: 1 that sets
executors, 15 that read the wall clock (transport deadlines, diagnostics, identities), 4 that
sleep or block (worker threads, the launcher) and 10 with file I/O under `game/` (startup
loads, the settings file, capture tools). No site was found that blocks a frame of a play
session: audio clips already decode on their own thread.

## Validation

- `cargo test --offline -j 2 --release -p tbg-world-client --lib` under the shared validation
  lock: 326 passed, 3 ignored.
- `cargo build --offline -j 2 --release -p tbg-world-client --bin tbg-world-client`, and the
  same with `--features system-trace`: both finish; the one warning (`line_forms` is never
  used) is on `main`.
- `cargo fmt --all -- --check`, `python3 scripts/refresh-content-catalog.py --check`,
  `python3 scripts/check-frame-rules.py`, `cargo metadata --locked` and `git diff --check`:
  clean. A scratch file with a sleep and a wall-clock read under `game/` made the frame rules
  check fail with both sites, and was removed.
- Server, core and loadtest suites were not run: no code of theirs changed.

## Not measured

- The owner's real COSMIC session, Windows and the Intel automatic profile.
- The launcher, the offline prototype scene and the Asset Lab, which do not install the frame
  core yet.
- Draw calls.
