# Origins Body Collision Audit: the "invisible barrier"

Branch `phase/origins-body-collision-audit`, stacked on `phase/origins-pose-polish`
(PR #151, `07ab79a2`). Diagnosis only. Nothing pushes bodies, and no gameplay rule,
number, content file, protocol message or authoritative code path changed:
`git diff 07ab79a2 -- crates/tbg-world-core/src crates/tbg-world-protocol crates/tbg-world-server content`
is empty. The additions are a client diagnostic overlay (F8) and a read-only core
example, `crates/tbg-world-core/examples/collision_audit.rs`.

## Root cause

The barrier is authoritative. It is not a client drawing error. Every live body
blocks a moving player as **one circle centered on the model origin**, of radius
`footprint_half_extent_cm`, plus `BODY_MARGIN_CM = 4`. This covers players on foot
or mounted, parked mounts, farmers, ordinary fauna and the forest creature
(`collision.rs:14`, `collision.rs:81-112`, `region/movement.rs:198-248`). Three
effects turn that circle into a wall the player can feel:

1. **The circle does not fit the models.** The animals are long and narrow. The
   starter raptor is 54 cm wide and 390 cm long, and its origin sits 135 cm behind
   the nose. Its 40 cm circle reaches 13 cm past each flank, but falls 95 cm short
   of its head. So two bodies that meet side by side stop with **30 to 83 cm of air
   between their skins**: 30 to 44 cm for raptor against raptor, 69 to 83 cm for
   raptor against irritator. The same circle lets a head sink up to 1.8 m into
   another body when it arrives nose first. On foot, the human circle is 22 cm
   against a 13 cm chest, so two people facing each other stop 23 to 33 cm apart.
2. **A step is all or nothing.** `sweep_and_slide` (`collision.rs:135-200`) tests
   the whole step. It rejects the step if it would end inside `r_a + r_b + 4`, and
   it never moves part of the way to contact. A body therefore stops anywhere from
   0 to one step short of the limit: up to 10 cm more on foot and on the
   ankylosaurus, 13 cm on the carnotaurus, and 14 cm on the raptor.
3. **Pressing into a body shows a rubber band.** The client predicts with static
   geometry only (`step_movement` in `game/sync/prediction.rs:113` and
   `game/sync/intents.rs:260`). While a key is held, the local model keeps walking
   into the other body. When the key is released, it is pulled back to the server
   pose. On loopback the drawn pose was 15 to 56 cm ahead of the server pose. The
   core harness shows 15 to 70 cm along the press axis for 1 to 6 unacknowledged
   ticks.

Moving by click adds a client-only layer. The Pilot inflates every animal by
`half_extent + step + 12 cm` (67 cm for the starter raptor) on 25 cm cells. It plans
detours a body length wide, and it stops short of goals beside an animal. It does
not see players, parked mounts or farmers at all (see *Client navigator*).

The two margins the brief named contribute little on their own. The 4 cm body
margin is 4 cm of a 30 to 83 cm gap. The 12 cm navigation margin only affects
click-to-move. Between two animals the picture is different: their boxes fit the
meshes, so the 10 cm `BODY_GAP_CM` between boxes, plus a step of 3 to 10 cm, is
most of the gap.

## How bodies collide today

| Mover | Obstacle | What the mover's step is tested against | Code |
|---|---|---|---|
| Player, on foot or mounted | Player, parked mount, farmer, forest creature, ordinary fauna | Circle of `half_extent`, plus 4 cm | `region/movement.rs:198-248`, `collision.rs:81` |
| Player | Colossal fauna (species with a contact attack: T-rex, brontosaurus, stegouros, aucasaurus) | Nearest point of a rounded spine (`colossal_body().nearest_spine`), plus 4 cm | `region/movement.rs:209-214`, `region/fauna/colossal.rs` |
| Fauna | Fauna | Oriented `BodyBox` (`body_half_length_cm` by `body_half_width_cm`), plus a 10 cm gap | `region/fauna/state.rs:457-476` |
| Fauna | Player, parked mount, farmer | Its own oriented box against the other's circle, plus 4 cm | `region/fauna/state.rs:477-489` |
| Farmer | Anything | No body test: walks its authored path through players | `region/farmers.rs:30-60` |
| Forest creature | Anything | Static terrain only (`steer_to`) | `region/encounter.rs:248`, `movement.rs:193` |
| Client prediction | Any live body | Nothing: static geometry only | `game/sync/prediction.rs:113`, `game/sync/intents.rs:260` |
| Client Pilot (click-to-move) | Animals only | Oriented box, plus `half_extent + step + 12` cm, on 25 cm cells | `navigation/pilot.rs:281-318`, `navigation/grid/mod.rs:13,96`, `game/obstacles.rs` |

The content already gives every species an oriented box. Its width matches the
mesh well: 60 cm against 59.7 cm for the toxodon, 30 cm against 30.3 cm for the
irritator. Fauna uses that box against fauna. A player who walks into a
non-colossal animal still meets its circle, though: 82 cm for the irritator,
whose half-width is 30 cm.

Two comments are out of date. `navigation/body.rs:2-3` and `game/obstacles.rs:2-3`
still say the server lets characters pass through animals. Since MOTION08 it
blocks them.

Other observed behaviour:

- **Head-on presses deflect.** When a press is aimed straight at a center,
  `tangent_slide` (`collision.rs:202-239`) picks a perpendicular tangent. The
  mover then slides sideways around the other body at 82 % of its speed rather
  than settling against it. See *Head-on press* below.
- **Anti-blocking zones.** Inside passage triggers, the stable yard and 140 cm
  around arrival pads, overlap is allowed (`region/movement.rs:252-272`). Tests
  and captures must start outside them.
- **Orders keep their own distances.** `Order::Follow` keeps 120 cm between
  bodies (`orders.rs:35,269`). Melee engage uses the bone touch distance with
  10 cm of slack (`orders.rs:37,262`), and mounting walks to the 85 cm dismount
  offset (`orders.rs:370`).

## Measurements

QA data lives outside the repository in `~/tbg-qa/collision-audit/`:

- `mesh_extents.json`: Blender 4.5. `tools/assets/previews/body_extents.py`
  reproduces it.
- `core_audit.json`: this branch's example.
- `surface_gaps.json`: `analyze_gaps.py`, which joins the two.
- `snaps/<case>/`: live captures.

Host: Intel Core i7-13620H (16 threads), NVIDIA GeForce RTX 4060 Laptop GPU
(driver 595.104.02), Linux. Other fronts were building on the same machine.

### Collider against model

The meshes were measured with `tools/assets/previews/body_extents.py`, in the
`Idle` pose at frame 0, deformed by the armature and scaled as the client scales
them (`presentation_scale`). All values are in cm from the origin. *Front* gives
the torso band (25 to 80 % of the height) and then the whole body (head).

Colossal species are left out of the table because they meet players with a spine
capsule rather than a circle. One check: the T-rex spine is 630 cm long, but its
model at scale 1.0 is 1,301 cm long (506 cm ahead of the origin and 795 cm
behind), so its head and tail reach well past the spine.

| Model | Circle radius | Mesh half-width | Mesh front (torso / head) | Mesh back | Species box (half length × half width) |
|---|---:|---:|---:|---:|---|
| `human_base` (on foot) | 22 | 32.2 (arms) | 12.7 / 21.7 | 14.3 | none |
| `farmer_carter` | 25 | 33.6 (arms) | 13.9 / 22.9 | 18.3 | none |
| Raptor, starter (×1.0) | 40 | 27.2 | 70.7 / 135.3 | 255.1 | none |
| Raptor, alpha (×1.3) | 52 | 35.4 | 91.9 / 175.8 | 331.6 | none |
| Carnotaurus | 48 | 34.5 | 139.0 / 139.9 | 286.3 | none |
| Ankylosaurus | 54 | 60.3 | 154.3 | 213.8 | none |
| Capybara, juvenile (×0.7) | 28 | 15.3 | 53.4 | 34.3 | 44 × 18 |
| Capybara | 40 | 21.9 | 76.3 | 49.0 | 62 × 25 |
| Toxodon | 90 | 59.7 | 158.9 | 131.2 | 145 × 60 |
| Irritator | 82 | 30.3 | 174.2 / 177.7 | 307.0 | 243 × 30 |
| Megatherium | 97 | 65.8 | 152.4 | 177.3 | 165 × 66 |

Each circle is wider than the flank and shorter than the body. No single radius
can fit a body that is 5 to 14 times longer than it is wide.

### Surface gap when movement is blocked

In each run the mover presses along one axis into a still body. Each start offset
inside one step was tried, so the stop distance covers the whole quantization
range. *Skins* is the sum of the two mesh extents that face each other. The gap is
the stop distance minus the skins. A negative gap means the models overlap.

| Pair (facing sides) | Circles + margin | Stop, center to center | Skins | Gap between surfaces |
|---|---:|---:|---:|---:|
| On foot vs on foot (chest to chest) | 22 + 22 + 4 | 48–58 | 25.4 | **+22.6 to +32.6** |
| On foot vs on foot (shoulder to shoulder) | 22 + 22 + 4 | 48–58 | 64.4 | −16.4 to −6.4 |
| On foot vs parked raptor (flank) | 22 + 40 + 4 | 66–76 | 59.4 | +6.6 to +16.6 |
| Raptor vs raptor (flank to flank) | 40 + 40 + 4 | 84–98 | 54.4 | **+29.6 to +43.6** |
| Raptor vs raptor (nose to nose) | 40 + 40 + 4 | 84–98 | 270.6 | −186.6 to −172.6 |
| Raptor vs farmer (flank to chest) | 40 + 25 + 4 | 69–83 | 41.1 | **+27.9 to +41.9** |
| Raptor vs juvenile capybara (flanks) | 40 + 28 + 4 | 72–86 | 42.5 | **+29.5 to +43.5** |
| Raptor vs capybara (flanks) | 40 + 40 + 4 | 84–98 | 49.1 | **+34.9 to +48.9** |
| Raptor vs toxodon (flanks) | 40 + 90 + 4 | 134–148 | 86.9 | **+47.1 to +61.1** |
| Raptor vs irritator (flanks) | 40 + 82 + 4 | 126–140 | 57.5 | **+68.5 to +82.5** |
| Raptor vs megatherium (flanks) | 40 + 97 + 4 | 141–155 | 93.0 | **+48.0 to +62.0** |
| Carnotaurus vs carnotaurus (flanks) | 48 + 48 + 4 | 100–113 | 69.0 | **+31.0 to +44.0** |
| Ankylosaurus vs ankylosaurus (flanks) | 54 + 54 + 4 | 112–122 | 120.6 | −8.6 to +1.4 |

Where the centimetres go, for raptor against raptor flank to flank: the circles
reach 25.6 cm past the two flanks, the margin adds 4 cm, and the step adds 0 to
14 cm. Together that gives 29.6 to 43.6 cm. For raptor against irritator, the
irritator's 82 cm circle alone accounts for 51.7 cm of the 68.5 to 82.5 cm.

The ankylosaurus is the only mount whose circle is close to its width: 54 cm
against 60.3 cm. Two ankylosaurus flanks therefore meet almost flush.

### Live check on loopback

The live checks ran the release client on the private 144 Hz display against
`tbg-world-server serve --dev`. Each case steers the local character straight at
the target's center and holds the press for 0.45 s. Each case ran twice: run 1
with the first build of the overlay, and run 2 with the final build, whose images
are below. Seven of the eight server stops fall inside the range the harness
predicts. The eighth is farmer run 2: Rosa kept walking her path away from the
raptor during the press, because farmers do not test bodies. A straight approach
leads with the
mounted character's head, so the server-side gaps are negative here: the head
is already inside the other body. The flank-to-flank gaps in the table above
are what the player sees when the bodies meet side on.

| Case | Server stop, center to center | Harness range | Drawn center distance | Prediction drift | Bone touch distance | Surface gap, server / drawn |
|---|---:|---:|---:|---:|---:|---:|
| Raptor, nose into a peer raptor's flank, run 1 | 88.4 | 84–98 | 46.2 | 43.7 | 161.6 | −73.2 / −115.4 |
| Same, run 2 | 94.2 | 84–98 | 80.6 | 14.6 | 162.1 | −67.9 / −81.5 |
| Raptor into farmer Rosa, run 1 | 70.5 | 69–83 | 19.9 | 55.6 | 178.6 | −108.1 / −158.7 |
| Same, run 2 (Rosa walking away) | 86.7 | 69–83 | 73.5 | 14.6 | 119.3 | −32.6 / −45.8 |
| Raptor into a juvenile capybara, run 1 | 78.1 | 72–86 | 54.1 | 29.7 | 122.9 | −44.8 / −68.8 |
| Same, run 2 | 72.9 | 72–86 | 37.2 | 43.3 | 154.4 | −81.5 / −117.2 |
| On foot into one's own parked raptor, run 1 | 68.0 | 66–76 | 38.9 | 29.7 | 69.0 | −1.0 / −30.1 |
| Same, run 2 | 68.2 | 66–76 | 50.0 | 20.4 | 95.5 | −27.3 / −45.5 |

The bone touch distance is the client's own estimate (`Bodies::touch_distance`:
bones plus 12 cm of flesh), measured along the line between the two centers. The
drawn distance is always shorter than the server's, by the prediction drift: while
the key is held, the screen shows the bodies further inside each other than the
server allows. On release, the drawn pose slides back to the server pose. That
pull-back is the elastic wall players describe.

### Head-on press

Two starter raptors stand on the same line in an open, live `WorldState`. One
presses east, straight at the other's center, for 20 ticks. Five start gaps were
tried. In every run the mover slid **84 to 86 cm sideways** around the peer. It
ended 103 to 111 cm from the peer's center (never under the 84 cm limit), with
59 to 73 cm left along the press axis. A head-on press never settles flush: the
circle deflects it.

### Client prediction against the server

The client replays unacknowledged inputs through `step_movement`, which tests
static geometry only (`prediction.rs:106-115`). Live bodies are never tested.
Pressing into any body therefore draws the local model ahead of the
authoritative pose, by the number of steps still in flight:

| Unacknowledged ticks | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---:|---:|---:|---:|---:|---:|
| Drawn ahead of the server along the press axis, raptor (cm) | 15 | 29 | 41 | 52 | 62 | 70 |

On loopback, the live drift while pressing was 14.6 to 55.6 cm (table above).

Over the network, more ticks are in flight, so the overshoot grows with latency.
The F8 lab shows the server pose as a white ring, joined to the drawn pose by a
magenta line.

### Client navigator (Pilot)

`Pilot::plan` (`navigation/pilot.rs:281-318`) inflates each animal box by
`wide + BODY_CLEARANCE_CM`, where `wide = half_extent + step_cm`. For the starter
raptor that is 40 + 15 + 12 = 67 cm on every side. It then stamps the boxes onto
a grid of 25 cm cells and string-pulls the path with the same inflation. Measured
with a toxodon placed across the path (`collision_audit` example):

- **Detour.** The raptor walks past a toxodon (half-box 145 × 60 cm) toward a goal
  behind it. Its center never comes closer than **212 cm** to the toxodon's
  center.
- **Goal beside the animal.** The raptor is asked to stop 10 cm from the
  toxodon's flank. Its center ends **110 cm** from that flank. The server would
  let it come to 74 cm (40 + 90 + 4 = 134 cm from the toxodon's center, and the
  flank is 60 cm from that center). The Pilot therefore stops 36 cm before the
  server would block, on top of the circle's own gap.
- **Live.** Around a juvenile capybara (half-box 44 × 18 cm), the purple box
  measures 111 × 85 cm in half-extents, that is 2.2 by 1.7 m. In a herd, these
  boxes merge into one wall (`pilot_detour` capture).

`animal_bodies` (`game/obstacles.rs`) returns only species and the forest
creature. Players, parked mounts and farmers are not obstacles to the Pilot. A
click-to-move route walks straight into them, the server blocks it, and the
Pilot's stuck check (`STUCK_WINDOW = 20` ticks) ends the order as unreachable.

## Performance baseline

Authoritative and navigation cost, measured by the `collision_audit` example in
release. The host was not idle: other fronts were compiling. Run A had a load
average of 11.2 and run B of 6.8. Both are given to show the noise. Times are in
µs, as p50 / p99.

| Operation | Bodies | Run A | Run B |
|---|---:|---:|---:|
| `sweep_and_slide`, one mover, all bodies in one cell | 10 | 2.31 / 2.40 | 0.57 / 0.57 |
| | 50 | 24.19 / 29.67 | 5.87 / 7.19 |
| | 100 | 35.49 / 87.46 | 18.21 / 22.11 |
| | 200 | 66.64 / 142.03 | 66.83 / 202.47 |
| `WorldState::step`, outer forest, all characters moving | 10 clustered | 13.12 / 21.98 | 13.44 / 50.60 |
| | 32 clustered | 36.22 / 42.68 | 38.37 / 94.18 |
| | 60 clustered | 82.41 / 153.17 | 73.85 / 86.73 |
| | 60 spread | 82.06 / 168.36 | 77.69 / 123.41 |
| `NavGrid::build`, outer forest | none | 835.57 / 1242.69 | 708.13 / 1103.88 |
| `Pilot` plan, raptor | 5 | 17.69 / 27.96 | 12.84 / 14.73 |
| | 20 | 264.39 / 368.50 | 239.05 / 536.04 |
| | 50 | 1888.05 / 2309.80 | 1539.22 / 2047.63 |
| `Pilot` follow tick, replans included | 50 | 0.08 / 1747.74 | 0.07 / 1491.76 |

Reading:

- **Server.** At today's densities the server's collision work is small. At
  20 Hz, 60 moving characters cost about 80 µs per tick, which is 0.16 % of one
  core. A dense crowd is the case to watch. With 200 bodies inside one 32 m cell,
  a single sweep costs about 67 µs, so 200 movers there would need about 13 ms
  per tick. Any richer shape test multiplies this inner loop.
- **Client.** The client's Pilot is the expensive part. A plan around 50 animals
  takes 1.5 to 1.9 ms (p99 up to 2.3 ms). It runs on the main thread whenever the
  body check asks for a replan (`BODY_CHECK_TICKS = 4`). That is a quarter of the
  8.3 ms frame budget behind the 120 FPS goal, so it shows up as a frame-time
  spike in busy herds. Shape-fitting work should keep the Pilot's cost in view.

GPU frame cost of the F8 overlay was **not measured**. During this front,
another front's GPU A/B timing batch was running on the same RTX 4060. A
concurrent profile would have been invalid, and it would also have corrupted
that front's numbers. The overlay is off by default. When off, its systems return
before drawing. When on, it adds a few hundred gizmo line segments for a dozen
visible entities. The FPS figure in the lab panel of the captures (63 to 103 FPS
in a 1280 × 720 window on a loaded host) is not a measurement. The matched
OFF/ON profile is queued for consolidation (see *Validation*).

## Diagnostic overlay

The F8 lab (also `--diagnostics` and `TBG_DIAGNOSTICS=1`) draws over the real
models. It reads live state only: `collision_debug::draw` uses the client's
copies of the content numbers, and the Pilot clearance and fauna gap are
duplicated as named constants because they are private in core.

- **Cyan, blue, amber or red cylinder:** the authoritative circle (local, player,
  parked mount, creature). It is drawn at 5 cm and 55 cm so it reads in front of
  the legs.
- **Thin amber ring:** the circle plus `BODY_MARGIN_CM`.
- **Green outline:** the bone-measured silhouette (`Bodies`, ADR-0025), which
  orders and bites already use.
- **White ring and magenta line:** the last server pose of the local character,
  and the drift to the drawn pose.
- **Yellow box and faint yellow box:** the species `BodyBox`, and the box plus its
  10 cm gap.
- **Orange stadium:** the colossal spine.
- **Purple box and spheres:** the Pilot's inflated obstacle and the planned
  waypoints.
- **Lab panel:** local radius, step and drift; for the nearest entity, the shown
  and server center distances, the server block distance, the bone touch
  distance and the surface gap.

To capture the same views, use a native build with `TBG_COLLISION_SNAP_DIR=<dir>`
and `TBG_COLLISION_SNAP_TARGET=peer|parked|farmer|fauna|pilot_detour`. The client
walks into the nearest such target, holds the press for 0.45 s, saves
`oblique.png`, `top.png` and `metrics.json`, and exits. Without the variable the
helper is not installed.

### Captures (Linux reference, release build, RTX 4060, Vulkan)

| Capture | What it shows |
|---|---|
| ![peer oblique](media/origins-body-collision-audit/peer-oblique.webp) | Local raptor (cyan) pressed nose first into a peer raptor's flank (blue). The white ring is the server pose, held at 94 cm; the drawn pose runs ahead of it (magenta). The green outlines show how far both real bodies reach past their circles. |
| ![peer top](media/origins-body-collision-audit/peer-top.webp) | The same contact from above: the head and neck cross the peer's body, while the circles barely meet. |
| ![farmer](media/origins-body-collision-audit/farmer-oblique.webp) | Raptor pressed into farmer Rosa while she walks. The panel shows the drawn center 51 cm from hers and the server one 80 cm away, against a 69 cm limit. |
| ![fauna](media/origins-body-collision-audit/fauna-oblique.webp) | Raptor pressed into a juvenile capybara. The capybara's circle (red, 28 cm), its species box (yellow) and the Pilot's box (purple) are visible, as is the drawn raptor 42 cm from the capybara while the server holds it at 85 cm. |
| ![pilot](media/origins-body-collision-audit/pilot-detour-top.webp) | From above, inside the farm herd: each capybara's purple Pilot box is about 2.2 by 1.7 m, and together they leave almost no free ground to plan through. |
| ![parked](media/origins-body-collision-audit/parked-oblique.webp) | On foot, pressed into one's own parked raptor (amber). The server holds the rider at 66 cm, the circle limit. By the bone silhouettes (green), the two bodies touch at 88 cm, so on the server they already overlap by 22 cm. |

## Reproduce

```bash
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo run --release -p tbg-world-core --example collision_audit -- --out core_audit.json
```

```bash
blender --background --factory-startup --python tools/assets/previews/body_extents.py -- \
  assets mesh_extents.json
```

The live captures used the fidelity QA fixture: a disposable PostgreSQL server
with `tbg-world-server serve --dev` on loopback. `~/tbg-qa/collision-audit/run_snaps.sh`
walks the character next to the farm targets over the wire, starts one wire peer
for the `peer` case, and runs the client on the 144 Hz private Sway display.

## Recommendations for the next phase (not implemented)

Each of these changes gameplay. Each needs the owner's approval and a GAME-DESIGN
entry marked **Proposed**.

1. **Fit the shapes.** For player steps against non-colossal fauna, use the
   oriented `BodyBox` the content already has, as the colossal path already does.
   Give mounts and humans an oriented capsule or box measured from the mesh: for
   the raptor, a spine about 27 cm wide running from the chest to the hips. Keep
   the circle only as the broad-phase radius.
2. **Move to contact.** Clamp the step to the time of first contact (integer
   bisection over the step is enough) instead of rejecting the whole step. This
   removes the 0 to 14 cm quantization.
3. **Shrink the margin.** Move `BODY_MARGIN_CM` from 4 to 0 or 1 once shapes fit.
   Keep the anti-blocking zones.
4. **Predict bodies.** Run the client prediction through `sweep_and_slide`, with
   colliders built from the latest snapshot. This removes the overshoot and the
   pull-back on release.
5. **Fix the Pilot.** Inflate by `half_extent + clearance` and check corners
   against the real integrator rather than adding a whole step. Add players,
   parked mounts and farmers to the obstacles. Update the stale comments.
6. **Settle on head-on presses.** When the press is aimed at the center
   (`dot == 0`), stop rather than slide sideways.
7. **Decide on farmers and the forest creature.** Today they ignore bodies while
   players collide with them.

Pushing, and shared contact resolution between moving bodies, stay out of scope
until these land.

## Validation

Work-front mode (`docs/VALIDATION.md`). The owner asked for this front to be
finished without extended test runs.

Run, and passed:

- `cargo fmt -p tbg-world-client -p tbg-world-core -- --check`: clean.
- `cargo build --release -p tbg-world-client --bin tbg-world-client`, under the
  shared lock with 2 jobs: finished in 1 m 59 s with no warnings. This is the
  binary used for the run 2 captures and the local install.
- `cargo run --release -p tbg-world-core --example collision_audit -- --out core_audit.json`,
  under the lock: exit 0.
- `tools/assets/previews/body_extents.py` in Blender 4.5.17: 26 models, no
  difference over 0.05 cm from the table used here.
- Live: 10 presses on loopback (5 cases, 2 runs each). Every screenshot was
  inspected.
- `git diff 07ab79a2 -- crates/tbg-world-core/src crates/tbg-world-protocol crates/tbg-world-server content`:
  empty. `git diff --check`: clean.

Queued for consolidation, not run:

- `cargo test --release -p tbg-world-client --lib -- game::collision_debug`: three
  new unit tests (C007 yaw axes, oriented box, stadium outline).
- `cargo clippy -p tbg-world-client --lib` and
  `cargo clippy -p tbg-world-core --example collision_audit`.
- A matched F8 OFF/ON GPU profile on the private display, once no other front is
  timing the GPU.
- Windows: F8 lab parity is Pending. Desktop web is Pending (web phase deferred);
  the WASM build of `collision_debug.rs` was not checked.
