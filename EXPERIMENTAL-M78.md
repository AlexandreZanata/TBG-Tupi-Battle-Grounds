# EXPERIMENTAL M-78 — lane queue trial (owner evaluation)

**STATUS: EXPERIMENTAL. NOT CANON. COMMITTED AS AN OWNER TRIAL.**

This is an owner trial of the lane-flow idea: keep the M-77 route/steering
and add a queue so an unengaged lane mission never walks past the ally ahead
on the same lane leg. It is committed separately so it can be reviewed,
measured or removed without pretending it is canon.

## What changed

| File | Change |
|---|---|
| `moba/core-moba/src/sim/lane_flow.rs` | **New temporary module.** Queue gate for `Brain::Lane` units with no target; deep spawn overlaps fall back to M-77. `ENABLED` toggles the whole experiment for A/B measurement. |
| `moba/core-moba/src/sim/movement.rs` | Calls the gate after the normal navigation step; lane marchers only yield to deep overlap in crowd pressure. |
| `moba/core-moba/src/sim/mod.rs` | Adds `mod lane_flow; // EXPERIMENTAL M-78 (owner trial)`. |
| `moba/core-moba/examples/lane_experiment.rs` | **Temporary** six-minute ten-bot measurement harness. |
| `moba/core-moba/examples/lane_scenario.rs` | **Temporary** isolated queue scenario. |
| `EXPERIMENTAL-M78.md` | This removal note. |

No canon rule, contract, protocol, client asset, 1v1 code or commit was
changed.

## Behavior

- Unengaged `Brain::Lane` units keep the M-77 route and local steering, but
  a queue gate holds them behind the nearest same-team lane marcher ahead on
  the same waypoint leg.
- A packed gate (deep spawn overlap) bypasses the gate and uses M-77 crowd
  handling until bodies are clear.
- Combat, jungle, pursuit, neutral return and every engaged unit are
  unchanged from M-77.
- No lateral column offsets are added in this trial. The earlier
  column-offset variant was measured and rejected because changing the
  widest body on a leg made minions trade columns and increased visible
  reversals.

## Measurements (seed 11, six-minute ten-bot match)

Same harness, M-77 (`ENABLED = false`) vs queue gate (`ENABLED = true`):

| Metric | M-77 | Queue trial |
|---|---:|---:|
| A → B → A per 100 moving lane ticks | 0.047 | 0.048 |
| Direction reversals per 100 moving ticks | 0.317 | 0.355 |
| Reversals > 80 mm per 100 moving ticks | 0.187 | 0.224 |
| Stance changes per unit-minute | 9.5 | 6.1 |
| Motion applied to attacking units (per 100) | 1.03 | 0.92 |
| Lane waypoints reached | 1184 | 1156 |
| Allied overlap ticks per lane tick | 0.52 | 0.45 |
| Deep overlap ticks per lane tick | 0.028 | 0.033 |

Core tremor is unchanged; stance churn and normalized overlap improve, lane
throughput is within 2.4 %. The trial is not a clear core-metric win and must
not be described as one.

Client-side motion probe on the zoomed lane recordings (same camera, seed and
warp; units differ because the simulation diverges):

| Metric (rendered) | M-77 | Queue trial |
|---|---:|---:|
| Reversals per 100 moving frames | 0.110 | 0.075 |
| Reversals > 80 mm | 1 | 0 |
| Walk frames | 13 288 | 15 398 |
| Idle frames | 4 009 | 2 586 |
| Total rendered distance | 1 412 | 1 481 |

Visual evidence (outside Git): `/tmp/tbg-lane-experiment/`
`baseline/` and `after/` contain zoomed lane videos, screenshots and motion
logs for `mid-march`, `bot-march`, `top-fight` and `mid-plaza` at seed 11.

## Validation already run (Linux, shared lock, two jobs)

```text
cargo clippy -p tbg-moba-core --lib -- -D warnings              → ok
cargo test -p tbg-moba-core --test motion --test navigation \
  --test decisions                                              → 27 passed
cargo check -p tbg-moba-core --lib                              → ok
```

Windows/desktop-web visual parity and the full suite were not run; this is a
temporary owner trial, not a phase delivery.

## Installed build

Only the 5v5 mode was installed; the 1v1 `tbg` binary was not touched.

```bash
moba/scripts/install-linux-moba.sh
tbg-moba --play --role mid --seed 11
```

The installer records the current tree in the version directory and
repoints only `~/.local/bin/tbg-moba`, `~/.local/bin/tbg-moba-server` and the
`TBG Arena 5v5` desktop entry. The build installed before this commit does
not contain the trial; rerun the installer to evaluate it.

Rollback to the M-77 installation:

```bash
ln -sfn ~/.local/opt/tbg-moba/0.1.0-0bf06173a878/tbg-moba ~/.local/bin/tbg-moba
```

## Remove this experiment

From `/data/tbg-p77-moba-roles-vision-map`:

```bash
git checkout -- moba/core-moba/src/sim/mod.rs moba/core-moba/src/sim/movement.rs
rm -f moba/core-moba/src/sim/lane_flow.rs \
      moba/core-moba/examples/lane_experiment.rs \
      moba/core-moba/examples/lane_scenario.rs \
      EXPERIMENTAL-M78.md
```

This trial is committed as an experimental change, not canon and not a
Windows/web parity claim. Remove it with the commands above if the owner
rejects it.
