# C022 — Rendering and presentation

**ID** — `C022`

**Version** — 0.1.0

**Status** — Partially implemented. P11 verifies the scoped live route on native Linux and Chrome WebGL2. Exact visual correspondence and Windows observations remain pending.

**Owner** — Origins client and presentation maintainers. The owner approves changes to the desktop visual correspondence policy.

**Consumers** — Linux, Windows, and desktop web players, client platform adapters, asset maintainers, and release validation.

## Scope

Defines the Technical Preview presentation for the two-region route, mounted
player, initial creature, targeting, attack feedback, transitions and
reconnection. Use Linux as the canonical desktop reference. Windows and desktop
web must provide the same presentation and visible behavior. Mobile, final
art, a world editor and additional visual platforms are future work. Product
scope is in [C001](C001-product-and-scope.md).

## Inputs and outputs

- **Inputs** — Replicated authoritative state, client sync status, resolved
  presentation assets, and normalized desktop input actions. Effective
  viewport, display scale, locale and quality settings determine presentation
  and are recorded in comparisons.
- **Outputs** — Shared world and HUD presentation, visible local interaction
  state, accessible feedback and normalized intent handed to client
  synchronization. Server rules remain authoritative for target validation,
  combat, movement and rewards. C009 defines prediction and reconciliation.

## Invariants

| ID | Required behavior |
| --- | --- |
| `C022-I01` | Use one presentation implementation and asset set for Linux, Windows and desktop web. Platform adapters may translate window, input, graphics or storage services internally while preserving visible behavior and appearance. |
| `C022-I02` | At the same effective settings and scenario state, Windows and desktop web must match the Linux reference. Required cases include layout, wrapping, fonts, assets, camera, materials, lights, shadows, effects, loading, errors, transitions and visible entity motion. Decoded game viewport colors and matched motion frames must correspond exactly. Owner approval is required for any contract exception. |
| `C022-I03` | Run client presentation at its render cadence. Regions and event rendering consume server state through client synchronization. A target highlight, attack animation or predicted movement cannot commit an authoritative result, reward or region change. |
| `C022-I04` | Provide keyboard and pointer controls with a visible focus order, readable textual status and interaction cues beyond color alone. Same normalized inputs at the same state produce the same client intent on all desktop targets. Unfocused or UI-consumed controls never leave stuck movement or trigger a world attack. |
| `C022-I05` | Use an elevated perspective camera with shared framing and controls. Keep connection, health, target, attack cooldown, reward, region, and passage/error feedback legible and consistent across targets. Keep normal gameplay attribution readable and actionable as required by the project license; the author's own builds omit the on-screen panel ([ADR-0023](../decisions/ADR-0023-protected-preview-and-classic-retirement.md)). |
| `C022-I06` | Each visual change records the intended Linux appearance and motion, the affected cases and the Windows/web observations. Record missing evidence as pending. Compiling a target or sharing a source path alone supplies no parity evidence. |

## Limits and open decisions

- Proposed common preview fixture uses 1920 × 1080 game viewport pixels at
  100% effective UI scale with a declared locale, camera, quality setup and
  content revision. P11 also selects a resized or scaled viewport case.
  Minimum supported dimensions and exact camera tuning are P11 decisions.
- Proposed review budgets are at most 24 MiB transfer for client content
  assets needed on the first entry route, at most 128 MiB of resident
  textures and meshes on the reference route, and at most 150 draw
  submissions per steady-state frame in the reference scene. The initial
  frame timing target is p95 ≤ 16.7 ms on each declared test rig during
  that scene. Count assets separately from the engine executable or WASM.
- Sweep the same preview path in the capital and forest with two mounted
  players and the initial creature where applicable. Record entry and
  passage transients separately. Hardware and instrumentation are open
  until P11 identifies them. These figures are proposals, with no measured
  result or supported-platform minimum.
- P11 uses WASD or arrow keys for movement, click or Tab to select a visible
  creature, Space to request a strike and R to reconnect. A pointer click over
  the HUD has no world action. The displayed compass and marked passage use
  authored bounds, with passage activation decided by the server.

## States and errors

The connection view leads through synchronization and region readiness to
interactive play. Passage displays a transition state until the incoming view
is ready. Loss of sync or connection shows a distinct recoverable state and
prevents actions against an obsolete view. Missing required assets, failed
render initialization and unsupported platform requirements show consistent
actionable errors. The client may reconnect and restore presentation when the
authoritative state is ready again. Client movement, facing, target, hit and
reward feedback follow confirmed or explicitly predicted state, as applicable.

## Concurrency and security

Asset loads and platform adapters may perform I/O asynchronously. Publish
only complete scene revisions compatible with the active synchronized view.
Discard stale asset completions and input events from prior scene/focus
contexts before they affect visible presentation. Adapters cannot authorize
actions or derive combat from render geometry. Keep local render diagnostics,
filesystem paths and untrusted display text out of user-facing protocol
errors.

## Persistence and compatibility

Persist local preferences under Origins application paths with compatible
defaults for the preview. Local display preferences never write gameplay
state. The client packages the shared presentation manifest and uses the
gameplay catalog identity from [C014](C014-content-and-assets.md). An older
layout or missing content fails through the shared connection or content
error flow. Root [project license](../../LICENSE) and applicable notices
govern visible attribution and packaging.

## Acceptance and evidence

P08 implements the shared Bevy scene, camera, input and HUD. Client interoperability and graphical evidence are recorded per target.
See [P08 evidence](../evidence/P08-MULTIPLAYER.md) and
[P11 evidence](../evidence/P11-DESKTOP-PRESENTATION.md).

- In each target, exercise entry, movement and facing, second-player
  visibility and AOI enter/exit, passage, target selection, attack and
  cooldown, confirmed reward, disconnect, and reconnect.
- Capture the same scenes, UI and selected matched motion frames using
  same-source packaged clients and asset hashes, matching seeds and
  authoritative ticks, render settings, locale, viewport, and effective
  scale. Compare decoded game viewport frames with the Linux reference.
  Exclude OS and browser chrome outside the game viewport. Inspect timing,
  trajectories, feedback and cleanup in motion sequences. A static image
  does not certify motion.
- Record build/asset hashes and source SHA, GPU, driver, OS or browser,
  graphics backend, scene and capture settings, plus actual pass, failure or
  pending by platform. Unresolved differences block the affected acceptance.
- Measure transfer from the asset request trace, memory from decoded
  resource accounting, submissions from renderer counters and frame times
  from a steady-state capture. Keep per-platform observations. P03 has no
  asset, runtime, or capture evidence.

## Planned implementation and evolution

The P11 client shares the camera, input mapping, HUD and scene across
desktop launch paths. Use [the asset pipeline](../ASSET-PIPELINE.md) for authoring
and import checks. glTF/GLB, LOD, instancing, culling, streaming and KTX2 are
future strategies that require demonstrated asset and platform compatibility.
Their adoption must preserve the approved visible result or obtain a recorded
contract change.
