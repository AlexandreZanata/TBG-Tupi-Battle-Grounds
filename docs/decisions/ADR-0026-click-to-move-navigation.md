# ADR-0026 — Click-to-move navigation that never trembles

**Status** — Accepted (owner request of 2026-12-01).

The owner reported that a click-to-move order could leave the raptor
"trembling" against something in its way without ever arriving, and asked
for a fix that follows how other games handle it, a contract that keeps it
from coming back, and tests of every kind of movement.

## What was wrong

A headless replay of 1,350 orders on the Outer Forest with the ADR-0025
client logic (see the evidence) found three faults:

1. **Overshoot at an unreachable click.** A click on water, a rock or past
   the edge planned a route to the nearest free cell, but the order only
   ended at the click itself. Each tick took a full 15 cm step at the last
   waypoint, overshot it and came back: 23% of random clicks never ended.
2. **Animal avoidance chose a new side every tick.** The client turned 30°,
   60° or 90° away from any body two steps ahead, re-deciding every tick,
   so a herd or a moving animal flipped it left and right.
3. **Long legs drifted off the planned line.** A step is split into whole
   centimeters per axis, so a heading can be off by up to about 4°. Aiming
   at the far end of a 50 m leg curved the walk meters to the side, into
   rocks the plan had avoided; the server then cut the step on one axis and
   the character slid or stalled (34% of orders had cut steps).

## Decision

Navigation moves into `tbg_world_core::navigation`, deterministic and
integer-only, used by the client (and available to bots and tests). The
server is unchanged: it still integrates the steering vectors it receives.
This is the usual structure of click-to-move games: a static walkability
grid with A* and path smoothing, units as soft obstacles planned around,
path following with lookahead, and stuck recovery.

- **Static planning.** A grid of 25 cm cells marks where the footprint
  plus a margin of one step fits. Weighted A* (weight 2) finds a cell
  path; string pulling, galloping then bisecting, keeps only the turns. A
  blocked click snaps to the open cells nearest it, preferring the side
  nearer the character, so a click mid-pond ends on the near shore.
- **Exact legs.** Before a leg begins, `walk` runs the server's own
  integrator along it from the character's actual position. A leg the
  integrator would cut is never followed.
- **Pursuit following.** The pilot aims 45 cm ahead of its projection on
  the leg rather than at the leg's end, which pulls it back onto the line
  every step; `walk` simulates exactly that.
- **Arrival.** A waypoint is reached within half a step plus 1 cm; the
  pilot never steers at a closer point. An order ends at the goal, or at
  the reachable point nearest it.
- **Animals as soft obstacles.** Bodies are stamped over the grid with a
  12 cm clearance and the plan is kept until the goal drifts 60 cm, a body
  enters the next 6 m of the leg, or the leg ends, with at least 8 ticks
  between plans. Bodies the character already touches are ignored so it
  can walk out. The engaged target is never an obstacle.
- **Stuck recovery.** If over 20 steering ticks the character covers less
  than a quarter of the distance it was steered, the pilot ignores the
  bodies and finishes on static geometry, where every leg is exact (the
  server lets characters pass through animals). If that stalls too, the
  order ends. Every order terminates.
- **Cadence.** The client advances the pilot once per sent step (20 Hz),
  not per frame.
- **Engage ends with the target.** An engage order ends when its target is
  not live (defeated or returning to its territory), and the selection
  follows the order every frame; before, a target that returned and came
  back left the character standing beside it without striking.

## Contract

C005 gains the navigation invariants N1–N8, guarded by the append-only
`crates/tbg-world-core/tests/adr0026_navigation_contract.rs`.

## Consequences

- Characters walk through an animal only when they are already inside its
  body or after the stuck fallback. Animal bodies still never overlap each
  other (ADR-0025).
- Planning costs a few microseconds per tick on average. Planning a new
  route cost at most 4.3 ms on a heavily loaded machine (load 12); it runs
  only on a new order or a replan. Building the grid for a region and
  footprint takes about 1.3–2.8 ms (grid builds only near edges and
  obstacles).
- The ADR-0024 client `pathing` and the ADR-0025 `avoidance` modules are
  removed.
