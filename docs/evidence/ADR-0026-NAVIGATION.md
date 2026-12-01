# ADR-0026 evidence — click-to-move navigation

Branch `phase/origins-beta`, 2026-12-01. Validation level: work front,
with the affected tests run once. The machine was shared with an asset
build (load average 9–12) during the timings.

## Reproduction of the reported tremble

`tbg_world_core` replay, Outer Forest, 450 orders per scenario (150 per
Evolution footprint 40/46/52 cm). The old logic is a faithful port of the
ADR-0025 client: a static route at the body's own extent, waypoints passed
within one step, the last waypoint never dropped, and the ±30°/60°/90°
animal avoidance re-decided every tick. The scratch harness is not kept;
the contract test below replaces it.

| Scenario | Logic | Ended | Trembled (A, B, A) | Never ended | Server cut a step |
|---|---|---|---|---|---|
| Random clicks (any point, also water, rocks, past the edge) | old | 346 | 83 | 104 | 153 |
| | new | 450 | 0 | 0 | 0 |
| Six still animals around the middle of the route | old | 336 | 61 | 114 | 118 |
| | new | 450 | 0 | 0 | 0 |
| Six animals pacing across the route | old | 441 | 26 | 9 | 134 |
| | new | 450 | 0 | 0 | 0 |

The traced failures matched the three causes in ADR-0026: overshoot around
a snapped click, avoidance flipping sides, and long legs drifting off the
planned line (the step's per-axis rounding bends a 50 m leg by meters).
Two more were found and fixed while building the pilot: a leg check whose
step budget ignored that analog steps are slightly shorter than 15 cm, and
a click in the middle of a pond that snapped to the far shore.

## Contract tests

```bash
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --release -p tbg-world-core --test adr0026_navigation_contract --lib navigation
```

| Test | Rule | Result |
|---|---|---|
| `n1_every_click_in_both_regions_ends_cleanly` | N1–N3, 840 orders, both regions, three footprints | ok (longest 1,160 ticks) |
| `n1_walkable_clicks_are_reached_exactly` | N1 | ok |
| `n2_clicks_on_obstacles_and_water_stop_at_the_nearest_reachable_point` | N1, N2 | ok |
| `n4_still_herds_on_the_way_are_passed` | N4 | ok (264 of 270 orders detoured) |
| `n5_moving_animals_never_trap_the_character` | N5 | ok (180 arrived, 0 gave up) |
| `n6_a_wall_of_animals_ends_the_order_cleanly` | N6 | ok |
| `n7_chasing_moving_targets_never_trembles` | N7 | ok |
| `n8_held_keys_never_jitter_against_walls` | N8 | ok |
| `pilot_is_deterministic` | determinism | ok |
| unit: grid equals the exact footprint test everywhere, routes, bodies | — | 3 ok |

`cargo test -p tbg-world-client --lib`: 27 passed.

## Cost

Release build, Outer Forest, 152,000 pilot steps over 300 orders with one
reused pilot (load average 12): p50 0.13 µs, p99 0.9 µs, p99.9 0.44 ms,
max 4.3 ms (a plan). Grid build for one footprint: 1.3–2.8 ms. The grid is
built once per region and footprint; plans happen on an order, a drifting
goal or a body on the leg, at most every 8 ticks.

## Client exercise

Local release server (`serve --dev`) and the release client in `--farm`
mode under Xvfb. In the first 95 s run the scripted orders walked through
the passage to the meadow, chased and struck capybaras and a Toxodon, and
grew to Alpha, with no errors in the log.

A 120 s run found one more stand-still: after a target went `Returning`
(back to its territory) the view dropped the selection but the engage order
went on, so once the target was live again the raptor stood beside it for
about 45 s and never struck (auto-strike needs a selection). Now an engage
order ends when its target is not live, and the selection follows the
order every frame (`orders::tests::an_engage_order_ends_when_its_target_stops_being_live`).
Over the next 200 s run the script engaged 43 times. Its longest pause
was 17.9 s, the respawn walk after a Toxodon defeated the raptor, and it
never stood still beside a target.

## Pending

- The owner's play check on the desktop.
- Windows and desktop web (same core code; not yet run there).
- Bots still use their own simple routes (`tbg-world-loadtest`); they can
  adopt the pilot later.
