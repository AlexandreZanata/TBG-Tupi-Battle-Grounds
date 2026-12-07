# ADR-0062: Running and stamina, on foot and mounted

- **Status:** Proposed (owner request of 2026-12-06; tuning values are proposals until measured and reviewed)
- **Date:** 2026-12-06
- **Contracts:** `C004`, `C007`, `C009`, `C011`, `C014`, `C022`
- **Builds on:** ADR-0024 (held steering), ADR-0027 (riding), ADR-0035 (individual mounts), ADR-0056 (outfit step), ADR-0058 (held-direction prediction)

## Context

Every body moved at one speed. A character held a direction and the authority integrated one
step of a fixed length per tick: 11 cm for the explorer on foot, 15 cm for the starter mount,
scaled by genetics for an owned dinosaur and by the outfit for the explorer. There was no way
to hurry and nothing to manage while travelling.

The run clips already exist. Every human and every mount ships a baked `run` clip, and the
client blends walk and run from the measured ground speed (`locomotion/gait.rs`). At 11 cm per
tick (2.2 m/s) the explorer jogs between the authored walk (1.4 m/s) and run (3.6 m/s) speeds.
The mounts' 15 cm per tick is already their authored run speed (3.0 m/s).

The owner asked for running and stamina for the dinosaurs and for the explorer on foot, end to
end, using those clips.

## Decision

1. **A held pace.** The movement setting a character holds gains a pace, `Walk` or `Run`, next
   to its direction. The pace travels with the steering sample and is applied in the same
   ordered input phase (C011-I02). It is an intention: the authority decides whether the body
   runs.

2. **One stamina pool per body.** The explorer has a pool for travel on foot and the ridden
   dinosaur has its own. All pools have the same size. The body that carries the character
   spends its pool while it runs and recovers it otherwise. The other body rests and recovers
   at the resting rate. Stamina is simulation state: it is not persisted, and a character that
   is admitted, changes region or swaps its dinosaur starts rested.

3. **One integer rule, shared.** `tbg_world_core::RunRules` holds the rule. Per tick, for the
   carrying body:
   - it runs when the pace is `Run`, a direction is held, it is not winded and stamina is left;
   - a running tick spends `drain_per_tick`; reaching zero makes the body winded;
   - any other tick recovers `walk_regen_per_tick` while a direction is held and
     `rest_regen_per_tick` while none is;
   - a winded body walks until it holds `recover_at` again.

   A running tick integrates the running step, `round(walk step × step_bps / 10 000)`, kept
   inside the 2..=100 cm movement bound. The walking step is the one the authority already
   uses, so genetics and the outfit carry into the run. A body pressed against a wall still
   spends: the rule reads the held setting, never the displacement.

4. **Tuning in content** (`content/mounts/starter-mount.json`, block `running`, catalog
   revision 26). Proposed values, at 20 ticks per second:

   | | Explorer on foot | Mount |
   | --- | --- | --- |
   | Running step | 164 % of the walk (11 → 18 cm, 3.6 m/s) | 140 % (15 → 21 cm, 4.2 m/s) |
   | Spend per running tick | 5 (a full pool lasts 10 s) | 4 (12.5 s) |
   | Recovery, walking | 2 per tick | 2 per tick |
   | Recovery, resting | 4 per tick | 4 per tick |

   Pool 1 000, a winded body runs again at 250. The explorer's run is the human run clip's
   authored speed. A mount's run is faster than its authored run speed, so the run clip plays
   at a higher cadence with its authored stride. A catalog without the block has no running:
   a `Run` pace walks.

5. **Wire 1.30.**
   - Client intent kind `0x1c Sprint`: `(dir_x: i8, dir_z: i8)`, the same bounds as `Steer`.
     `Steer` keeps meaning a walking pace.
   - `Snapshot` and its delta header gain `self_stamina: u16` after `self_experience`: what is
     left of the carrying body's pool, with bit 15 set while it is winded. Only the recipient
     sees its own value. Other bodies' stamina is not replicated: a running body is seen by its
     speed.

6. **Prediction.** The local prediction (ADR-0058) replays the same rule: each unconfirmed
   steering sample carries its pace, and the replay advances a copy of the stamina value from
   the baseline snapshot one tick at a time, choosing the running or the walking step exactly
   as the authority will. The frame the pool runs out is predicted, not corrected.

7. **Presentation.** The body that carries the character shows a stamina gauge in its unit
   frame. It is drawn only while the pool is not full or the run key is held. The gauge turns
   to its winded colour while the body cannot run. Holding **Left Ctrl** or **Right Ctrl**
   runs. Shift stays the PvP target modifier: a run key on Shift would turn a click on another
   explorer while sprinting into an attack order.

## Consequences

- No new clip is authored. Mounts play their run clip faster than authored while sprinting.
  A dedicated gallop clip remains possible later and needs no rule change.
- Speed bounds do not change, so collision sweeps, the spatial index and remote interpolation
  keep their limits. The fastest proposed body moves 4.2 m/s, under the interpolation cut.
- Two stamina values and a pace per character, and one branch per character per tick. No
  allocation and no extra message.
- A snapshot is two bytes longer when stamina is not full or changing, one otherwise (delta).
- Golden fixtures move to `v1_30.hex`: every snapshot and delta frame changes.
- Wild creatures and farm animals are unchanged. They already have their own flee and charge
  speeds.

## Not decided here

- Items or equipment that change stamina. The existing "Restorative Tonic" stays a healing
  item.
- Stamina costs for attacks or dodges.
- A persisted or per-individual pool size (a genetic endurance trait).
