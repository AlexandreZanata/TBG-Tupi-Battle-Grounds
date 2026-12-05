# Origins Dynamic Body Contact — evidence (ADR-0044)

- **Date:** 2026-12-04
- **Branch:** `phase/origins-body-contact`, stacked on the body-collision audit (PR #152)
- **Decision:** [ADR-0044](../decisions/ADR-0044-dynamic-body-contact.md)
- **Rules:** [GAME-DESIGN MOTION11](../GAME-DESIGN.md)
- **Visual contract:** [Dynamic Body Contact presentation](../ui/DESKTOP-UI-CONTRACT.md)
- **Audit this answers:** [ORIGINS-BODY-COLLISION-AUDIT](ORIGINS-BODY-COLLISION-AUDIT.md)
- **Deployment:** none.

## What changed

The audit found invisible barriers. MOTION08 stopped every living body at a footprint circle plus 4 cm, and fauna kept a rigid box. Now every living body has an anatomical contact volume, and one deterministic integer solver resolves all body contacts in a region each 20 Hz tick:

- Heavier bodies push lighter ones within bounded per-tick budgets.
- Nothing passes through a body or a wall.
- A push never counts as an attack.

The same solver runs in the client's local prediction. The Pilot prices living bodies as a cost, not a wall. A pushed body shows a small weight shift and recovers its balance.

## Properties per body (`content/physics/bodies.json`)

Capsule offsets are in centimetres along the body's facing (+ is forward). Length × width is the contact volume's extent; the tether is the service-NPC authorized radius. Mobility, resistance and friction are in ‰.

| Key | Mass (kg) | Mobility / resistance / friction | Push cap (cm/tick) | Capsules | Length × width (cm) | Tether (cm) |
|---|---:|---|---:|---|---|---:|
| `rider` | 80 | 1000 / 200 / 300 | 4 | r20 [0, 0] | 40 × 40 | — |
| `farmer-grower` | 75 | 300 / 600 / 500 | 6 | r19 [0, 0] | 38 × 38 | 60 |
| `farmer-storekeeper` | 80 | 300 / 600 / 500 | 6 | r20 [0, 0] | 40 × 40 | 60 |
| `farmer-carter` | 85 | 300 / 600 / 500 | 6 | r24 [0, 0] | 48 × 48 | 60 |
| `starter-mount` | 250 | 1000 / 300 / 250 | 6 | r26 [-54, 44] · r12 [44, 128] | 220 × 52 | — |
| `starter-mount-adult` | 380 | 1000 / 300 / 250 | 6 | r29 [-61, 51] · r14 [51, 146] | 250 × 58 | — |
| `starter-mount-alpha` | 550 | 1000 / 300 / 250 | 6 | r33 [-77, 57] · r15 [57, 165] | 290 × 66 | — |
| `carnotaurus-forest` | 600 | 1000 / 300 / 250 | 6 | r33 [-57, 27] · r25 [27, 115] | 230 × 66 | — |
| `carnotaurus-crimson` | 600 | 1000 / 300 / 250 | 6 | r33 [-57, 27] · r25 [27, 115] | 230 × 66 | — |
| `carnotaurus-obsidian` | 600 | 1000 / 300 / 250 | 6 | r33 [-57, 27] · r25 [27, 115] | 230 × 66 | — |
| `ankylosaurus-moss` | 900 | 800 / 500 / 300 | 4 | r52 [-60, 60] · r30 [60, 124] | 266 × 104 | — |
| `ankylosaurus-iron` | 900 | 800 / 500 / 300 | 4 | r52 [-60, 60] · r30 [60, 124] | 266 × 104 | — |
| `ankylosaurus-ember` | 900 | 800 / 500 / 300 | 4 | r52 [-60, 60] · r30 [60, 124] | 266 × 104 | — |
| `forest-creature` | 200 | 1000 / 300 / 250 | 6 | r26 [-50, 80] | 182 × 52 | — |
| `capybara-juvenile` | 18 | 1000 / 100 / 200 | 8 | r14 [-26, 36] · r9 [36, 51] | 100 × 28 | — |
| `capybara` | 50 | 1000 / 150 / 200 | 7 | r21 [-29, 49] · r13 [49, 67] | 130 × 42 | — |
| `capybara-elder` | 75 | 1000 / 200 / 250 | 6 | r26 [-34, 54] · r16 [54, 84] | 160 × 52 | — |
| `bauruemys` | 40 | 800 / 400 / 400 | 4 | r30 [20, 30] · r14 [30, 56] | 80 × 60 | — |
| `campinasuchus` | 60 | 1000 / 200 / 300 | 6 | r17 [7, 53] · r7 [53, 113] | 130 × 34 | — |
| `gasparinisaura` | 20 | 1000 / 100 / 200 | 8 | r15 [-5, 5] · r9 [5, 51] | 80 × 30 | — |
| `jakapil` | 15 | 1000 / 150 / 250 | 8 | r18 [-2, 12] · r10 [12, 60] | 90 × 36 | — |
| `buitreraptor` | 4 | 1000 / 100 / 200 | 8 | r13 [-7, 17] · r7 [17, 63] | 90 × 26 | — |
| `terror-bird` | 130 | 1000 / 250 / 250 | 6 | r28 [-62, 12] · r10 [12, 90] | 190 × 56 | — |
| `terror-bird-alpha` | 200 | 1000 / 250 / 250 | 6 | r35 [5, 15] · r12 [15, 108] | 150 × 70 | — |
| `austroraptor` | 350 | 1000 / 300 / 250 | 6 | r35 [-5, 65] · r9 [65, 191] | 240 × 70 | — |
| `irritator` | 450 | 1000 / 300 / 250 | 6 | r29 [-51, 51] · r16 [51, 164] | 260 × 58 | — |
| `irritator-alpha` | 650 | 1000 / 300 / 250 | 6 | r34 [-66, 66] · r18 [66, 192] | 310 × 68 | — |
| `secernosaurus` | 500 | 900 / 400 / 300 | 5 | r36 [6, 84] · r13 [84, 197] | 240 × 72 | — |
| `mussaurus` | 600 | 900 / 400 / 300 | 5 | r52 [12, 68] · r15 [68, 245] | 300 × 104 | — |
| `stegouros` | 180 | 900 / 400 / 300 | 5 | r30 [10, 60] · r18 [60, 112] | 150 × 60 | — |
| `toxodon` | 1,100 | 900 / 450 / 300 | 5 | r57 [-63, 93] · r33 [93, 127] | 280 × 114 | — |
| `toxodon-ancestral` | 1,800 | 800 / 500 / 300 | 4 | r74 [-86, 86] · r46 [86, 164] | 370 × 148 | — |
| `megatherium` | 1,500 | 900 / 450 / 300 | 5 | r64 [-36, 26] · r28 [26, 132] | 260 × 128 | — |
| `megatherium-alpha` | 2,400 | 800 / 500 / 300 | 4 | r79 [-41, 31] · r37 [31, 133] | 290 × 158 | — |
| `aucasaurus` | 700 | 900 / 450 / 300 | 5 | r57 [7, 93] · r26 [93, 244] | 320 × 114 | — |
| `aucasaurus-alpha` | 900 | 900 / 450 / 300 | 5 | r61 [1, 119] · r28 [119, 272] | 360 × 122 | — |
| `tyrannosaurus-rex` | 7,000 | 500 / 700 / 400 | 3 | r45 [-600, -60] · r100 [-40, 110] · r50 [110, 450] | 1145 × 200 | — |
| `ancestral-brontosaurus` | 15,000 | 400 / 800 / 400 | 2 | r90 [-700, -330] · r175 [-150, 60] · r90 [60, 330] | 1210 × 350 | — |

Calibration is offline:

1. `tools/assets/previews/body_extents.py` slices each Asset Factory model in Blender at 10 cm. The output is in `~/tbg-qa/body-contact/mesh_slices.json`.
2. `tools/assets/previews/fit_body_capsules.py` fits the capsules.
   - Torso: the slices at least 60 % of the widest, radius at the 75th percentile.
   - Head: radius no larger than the torso.
   - Tail: colossal families only.
   - Upright humans: a circle.

There are four overrides:

- **Carnotaurus and ankylosaurus coats** use the starter-mount fit scaled to their models.
- **Tyrannosaurus Rex** uses three capsules that include the tail.
- **Ancestral brontosaurus** has no neck capsule: the neck passes high above riders, and contact is 2D.

Rules that hold for every profile:

- The catalog validator rejects any profile outside its bounds.
- Mass never decreases along an Evolution line, and elites are never lighter than their species.
- No profile depends on genes.

## Algorithm

1. **Snapshot.** At the start of the tick the region records every live body's pose and riding state.
2. **Proposals.** Players, riding, the creature and farmers move against static geometry only. Fauna also steer around bodies, measured on contact volumes: no step that brings an animal within 10 cm of another animal or 4 cm of anyone else, and closer than it was.
   - A body that appeared or changed riding state starts where it is, as a teleport.
   - Mounting and dismounting bodies are locked.
   - Explorers in passages, the stable yard and near arrival pads are ghosts.
3. **Broad phase.** A uniform grid of 256 cm cells covers each body's swept bounds, grown by its push budget and the 2 cm skin.
   - A pair is kept only in the cell that holds the low corner of the two bounds' intersection: no duplicates, canonical `(low, high)` order, sorted.
   - Buffers are reused between ticks.
4. **CCD.** Fast pairs are sub-sampled and pulled back to their first touch.
5. **Iterations.** Up to 3, ending early when no pair overlaps. For each pair in order:
   - the overlap is split by weight, `mobility × (1000 − resistance) / mass`;
   - on a pair's first touch, the yielding body slides along the other's surface by up to 82 % of its own step, on the side it is already offset to, then friction applies;
   - each body's share is capped by its own step plus `max_push × mobility × min(partner mass / own mass, 3)`;
   - leftovers go to the other body;
   - a push moves along each axis only where static geometry allows, halving toward the wall.
6. **Fallback.** Any pair that ended deeper than it started has its movers reverted, position and facing.
7. **Write-back.** Resolved poses update the entity and the 32 m AOI index. A passage entry survives only if its explorer is still in the trigger.

### Complexity

- **Broad phase:** O(n + c) per tick, where c is the number of cell entries. It never searches all pairs.
- **Narrow phase and solver:** O(iterations × pairs × 9 capsule pairs).
- **Memory:** linear in bodies, with buffers reused.
- **The AOI index and replication are untouched.** The contact pass only moves positions before views are projected.

## Benchmarks

Measured with `cargo run --release -p tbg-world-core --example body_contact_bench -- --out ~/tbg-qa/body-contact/bench.json` on an i7-13620H (16 threads, one used), on 2026-12-04. Every grid run asserts the same pair set as the all-pairs reference.

### Broad phase (µs per tick, 400 runs)

| Crowd | Method | p50 | p99 | Candidates | Duplicates skipped | Pairs |
|---|---|---:|---:|---:|---:|---:|
| 64 clustered | `all_pairs` | 2.1 | 4.1 | 2,016 | 0 | 43 |
| 64 clustered | `aoi_index_32m` | 23.6 | 124.9 | 2,016 | 0 | 43 |
| 64 clustered | `contact_grid_200cm` | 3.6 | 7.4 | 142 | 26 | 43 |
| 64 clustered | `contact_grid_256cm` | 3.3 | 7.0 | 162 | 23 | 43 |
| 64 clustered | `contact_grid_400cm` | 2.5 | 6.2 | 207 | 10 | 43 |
| 128 clustered | `all_pairs` | 9.2 | 31.6 | 8,128 | 0 | 150 |
| 128 clustered | `aoi_index_32m` | 45.3 | 150.0 | 8,128 | 0 | 150 |
| 128 clustered | `contact_grid_200cm` | 10.0 | 21.9 | 521 | 142 | 150 |
| 128 clustered | `contact_grid_256cm` | 9.7 | 20.8 | 604 | 120 | 150 |
| 128 clustered | `contact_grid_400cm` | 12.8 | 38.9 | 688 | 59 | 150 |
| 128 spread | `all_pairs` | 11.5 | 39.4 | 8,128 | 0 | 2 |
| 128 spread | `aoi_index_32m` | 7.1 | 14.1 | 301 | 0 | 2 |
| 128 spread | `contact_grid_200cm` | 5.9 | 22.1 | 7 | 2 | 2 |
| 128 spread | `contact_grid_256cm` | 4.8 | 9.6 | 9 | 1 | 2 |
| 128 spread | `contact_grid_400cm` | 3.7 | 6.4 | 10 | 0 | 2 |

The 32 m AOI index cannot separate bodies in a crowd: one cell holds everyone, so it tests all pairs plus its map overhead. The contact grid at 256 cm tests 162 candidates instead of 2,016 for 64 clustered bodies, and 9 instead of 8,128 when 128 bodies are spread out.

### Solver (µs per solve of one random crowd tick)

| Bodies | p50 | p99 | Max | Contacts | Iterations | Residual (cm) |
|---:|---:|---:|---:|---:|---:|---:|
| 16 | 1.4 | 2.6 | 9.2 | 0 | 1 | 0 |
| 64 | 16.9 | 25.5 | 40.2 | 8 | 3 | 27 |
| 128 | 37.5 | 82.1 | 176.6 | 20 | 3 | 30 |

The random crowds start with deep overlaps: a capybara can spawn inside a toxodon. Pushes are capped per tick, so a deep overlap takes several ticks to clear; that is the residual shown. In play, bodies arrive one step at a time and the residual stays at 0–2 cm. The contract tests assert this.

### Full region steps (µs, Outer Forest, 200 ticks, every mover steering every tick)

| Mode | Movers | p50 | p99 | Max | Broad-phase pairs (last tick) | Contacts (last tick) |
|---|---|---:|---:|---:|---:|---:|
| legacy_motion08 | 10 clustered | 15.1 | 21.6 | 28.6 | 0 | 0 |
| legacy_motion08 | 60 clustered | 101.1 | 267.9 | 375.5 | 0 | 0 |
| legacy_motion08 | 60 spread | 93.0 | 182.9 | 223.7 | 0 | 0 |
| dynamic_contact | 10 clustered | 30.2 | 98.6 | 139.1 | 23 | 6 |
| dynamic_contact | 60 clustered | 76.4 | 217.1 | 299.0 | 73 | 6 |
| dynamic_contact | 60 spread | 49.7 | 87.6 | 186.9 | 14 | 6 |

With 60 clustered explorers, a Dynamic Body Contact step is faster than MOTION08's per-mover circle sweeps. With 10 it costs about 15 µs more. Every case stays far below the 50 ms tick and the C024 targets.

## Real client, before and after (Linux, private GPU display)

The same scripted runs were made with the MOTION08 build (`579b2234` client, server and content) and this branch's release build. Each run used a fresh local fixture. The client's env-gated collision capture drives the explorer into its target with the F8 lab on, then saves the close-ups and its measured distances. The QA scripts live in `~/tbg-qa/body-contact/` (`record_cases.sh`, `autofarm_rec.py`, `assemble.sh`).

| Case | MOTION08 (before) | ADR-0044 (after) |
|---|---|---|
| Explorer on foot into its parked raptor, off the arrival pad | Held by an invisible circle 68.6 cm from the raptor's centre. Prediction drew it 60 cm away, inside the neck, then it snapped back. | Meets the flank 48 cm from the spine (capsule radius 26 + rider 20 + skin 2) and stands against it, with no snap-back. The raptor does not move (anchored). |
| Two mounted explorers (one a wire peer) on the open west road, far from every pad | The raptors cross through each other with the riders almost on top of one another: centres 47 cm apart, inside the 84 cm circle MOTION08 claimed to enforce. Prediction drift 15 cm. | Flank to flank, touching without overlap: centres 56 cm apart (two torso capsules plus skin). Prediction drift 0 cm. |
| Mounted explorer into a capybara juvenile | Centres 81.4 cm apart; prediction drift 30 cm. | Centres 79.6 cm apart. The capybara steps aside on its own (fauna body steering). |
| Auto-Farm, Capybara Jr., 40 s with the F8 lab on | It hunts, then the client is dropped with "Connection rate limited" at about 30 s. | It hunts for the whole run: the target stays locked, shots and kills continue, and the raptor evolves. The server counted no body contact during the hunt, so nothing could cancel it. |

Captures on the plaza arrival pads show overlapping explorers in both builds: within 140 cm of a pad explorers are ghosts by design, so nobody can block an arrival. The Auto-Farm runs are one sample each. The pre-change disconnect is recorded as observed, not as an effect of this change.

| Clip or still | Shows |
|---|---|
| [parked-before-after.mp4](media/origins-body-contact/parked-before-after.mp4) | Walking into the parked raptor |
| [peer-before-after.mp4](media/origins-body-contact/peer-before-after.mp4) | Two mounted explorers, off the pads |
| [autofarm-before-after.mp4](media/origins-body-contact/autofarm-before-after.mp4) | The Auto-Farm hunt |
| `media/origins-body-contact/{parked,peer,fauna}-{oblique,top}-{before,after}.webp` | F8 close-ups |

Live server counters from the post-change fixture (`/metrics`, all cases): in the capital, up to 11 bodies, 127 touches, 0 CCD sweeps and 100 fallback reverts. The residual is the deepest overlap left after a tick: 33 cm at most. It comes from explorers who leave a ghost zone (a pad or a passage) while still overlapping one another. The solver separates them within its per-tick push budgets instead of teleporting them apart. The fallback returns any mover that would end a tick deeper inside another body than it began, which is where the reverts come from. A core probe reproduced the effect: three explorers leaving the capital arrival pad together left a 10 cm residual on their first tick outside the ghost zone and none after. Dismounting all three added none. The reverts were not attributed case by case.

## Limits

- **Facings.** There are eight facings (C007). Diagonal contacts round to whole centimetres per axis and settle up to 5 cm wider.
- **2D only.** Contact has no height: necks and tails above riders are left out, and nothing is stepped over.
- **Sliding, not stopping.** A walker pressing straight into a body slides along it at up to 82 % of its step. Walkers sidestep each other and round parked mounts, as under MOTION08; holding someone in place needs a blocker that keeps stepping into their path.
- **Bounded pushes.** Deep overlaps clear over several ticks. Spawns and teleports are placed clear of bodies by their own rules (multi-ring dismount, spawn pads).
- **Prediction.** The client holds other bodies where the last snapshot showed them, so a fast-moving pusher can still cause a small correction. It glides over two ticks.
- **Parked mounts in prediction.** The client tells a parked mount from a ridden one by its rider hint only; with parked mounts anchored, both sides treat it as immovable.

## Abuse protections

- **No griefing at chokepoints.** Explorers are ghosts in passages, the stable yard and within 140 cm of arrival pads.
- **No forced travel.** A push never triggers a passage: entries are re-checked after contacts are resolved. It never crosses a wall, because pushes use the same static sweeps as movement.
- **Bounded displacement.** A body moves at most its own step plus its push cap times the 3× boost per tick. Explorers on foot are pushed at most 12 cm per tick, even by a colossal.
- **No combat side effects.** Pushing produces no attack result, damage, notoriety or crime. Contract c2 asserts no damage and no attack results.
- **Service NPCs.** A farmer stays within 60 cm of its work path and recovers 2 cm per tick. Contract c6 asserts it.
- **Disconnected riders** in grace have no body, so they cannot be used as walls.
- **Mounting and dismounting** bodies are locked, so nobody can shove a rider out of the saddle animation.
- **Parked mounts are anchored** (`parked_mobility_permille: 0`), so nobody can drag another explorer's mount away or push it into a passage or a wall.
- **No genetic advantage.** Profiles depend on species and Evolution form only.
- **Rollback.** `contact.mode: legacy`, or removing the `physics` catalog entry, restores MOTION08–09.

## Tests

See the PR description for the commands and results of this change's targeted consolidation.
