# ADR-0060: Performance core and binding performance rules

- **Status:** Proposed with the owner's request of 2026-12-06 for a base module and rules that
  keep the game light and fluid on every machine as modules are added. Nothing is deployed.
- **Date:** 2026-12-06
- **Scope:** Client module layout, HUD systems that wrote unchanged values, one CI step and
  documentation. No gameplay, wire, server, asset or render output change.
- **Builds on:** [ADR-0058](ADR-0058-held-direction-prediction.md),
  [ADR-0059](ADR-0059-frame-schedule-executor.md).
- **Evidence:** [Performance core](../perf/evidence/PERFORMANCE-CORE-2026-12-06.md).

## Context

The Ultra fluidity work found its costs in structure, not in any one system: how schedules were
dispatched and which clock the presentation read. The per-system trace of Explorer City shows a
healthy base. The game's own 87 systems add up to 0.64 ms a frame, and the rest of the main
world's update is engine work that grows with what the game spawns: UI nodes, entities,
transforms.

Nothing kept it that way. The practices lived in evidence documents and in the habits of
whoever wrote each module, and several agents add modules in parallel. The executor policy was
one function called from one place, and no tool showed a module that broke a practice.

## Decision

1. **`crates/tbg-world-client/src/perf/` is the client's frame core.** `perf::install` is the
   one call an app makes after its last plugin. The folder holds the schedule executor policy
   (ADR-0059) and the tools that audit a frame: the per-system trace, the write census
   (`TBG_WRITE_CENSUS`) and the hidden UI inventory (`TBG_HIDDEN_UI`). The audit tools compile
   only with `--features system-trace`.
2. **[`docs/perf/RULES.md`](../perf/RULES.md) binds every change** to a frame, tick, render or
   asset path, and `AGENTS.md` points to it. Each rule carries the measurement that made it a
   rule and the way to check it.
3. **`scripts/check-frame-rules.py` runs in the CI quality lane.** It checks the rules a
   pattern can check: only the frame core sets an executor (F1), frame code does not read the
   wall clock (F4), and nothing sleeps, blocks or does file I/O in game systems (F5). Every
   existing exception is listed in the script with its reason, and a listed file that becomes
   clean fails the check until it is removed from the list.
4. **The HUD writes a component only when its value changes.** The write census found sixteen
   UI components and two markers stored on every frame with the character standing still, among
   them the display of three closed panels. Each made the engine lay the HUD out again. The
   systems now compare before they store (rule F3).

The online game installs the core. The launcher, the offline prototype scene and the Asset Lab
keep Bevy's default executor until each is measured.

## Consequences

- The census standing still went from eighteen needless writes a frame to none: it now lists
  only the minimap's pulsing passage pin. The layout system's mean fell from 0.421 and 0.437 ms
  a frame to 0.369 and 0.409 (trace builds), and the update's median alone from 2.97 to
  2.89 ms in the clean pair of release runs. The frame rate did not change beyond the spread
  between rounds, and frozen stills stay at the same-build floor.
- 547 of the HUD's 711 UI nodes sit in subtrees hidden with `Display::None`, and the engine's UI
  systems cost 1.0 ms a frame in the trace build. The inventory orders them: the settings modal
  (175 nodes) and the full map (102) come first. They are not converted here.
- A pull request that reads the wall clock in frame code, blocks in a system or sets an
  executor fails the quality lane until the site is fixed or listed with its reason.
- The audit found no site that blocks a frame of a play session. Audio clips already decode on
  their own thread, and the remaining file and clock reads are startup loads, the transport,
  identities and capture tools.
- `schedule_executor.rs` and `system_trace.rs` moved under `perf/`. Both arrived with this
  branch, so no other code named them.

## Rejected

- **Helpers nothing calls.** A cadence run condition and a time-sliced work budget were
  designed and left out: no system in the game needs either today. A rule (F2, F7) says when to
  add one.
- **A cap on bytes uploaded to the GPU per frame.** In 1,400 traced frames one image upload
  took 6.4 ms and the 99th percentile was 0.22 ms. A cap changes on which frame an asset
  appears, and no capture here shows the hitch it would remove.
- **Rebuilding every closed panel now.** More than twenty panels hide with `Display::None`.
  Rule F8 covers new panels; the inventory orders the existing ones for conversion one at a
  time, each with its own check.
- **Disabling hidden UI entities instead of despawning them.** The panels' own systems would
  stop seeing their nodes, and a reopened panel could show stale content for a frame.
- **Thin link-time optimization with one codegen unit a crate.** The workspace declares no
  build profile, so this was built and measured against Cargo's defaults. Explorer City alone
  ran at 99.0 and 97.7 FPS on the defaults and 102.9 and 95.6 with it; Outer Forest at 122.9 and
  113.7 against 125.9 and 125.8; the city with 25 players, one clean round, at 88.2 against
  85.2. That is no gain beyond the spread between rounds, for a clean client build of 19
  minutes and hosted release jobs that run under a 45 minute limit. Not adopted.
