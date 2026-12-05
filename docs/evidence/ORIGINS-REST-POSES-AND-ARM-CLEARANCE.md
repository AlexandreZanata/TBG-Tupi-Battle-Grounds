# Origins rest poses and arm clearance (ART-015 0.2.0, Proposed)

Branch `phase/origins-rider-rest-diagnosis` (PR #150), on top of the mounted
rest fix. Linux is the visual reference. Client presentation only: no shot,
reload, aim, damage, range, cadence, reload time, authoritative tick, wire
message or server change.

The owner asked for two things on this branch:
1. **Rest poses:** a professional rest system for the explorer, mounted and
   on foot, with each weapon's own carry.
2. **Arm clearance:** an anatomical guard for the arms in the existing IK,
   extending the legs' mount clearance to the arms and the weapons.

The attached images did not reach this session, so every case was
reproduced in the Pose Lab, driven as play drives the local rider.

## What changed

### Rest poses (`rest` in `weapons.json`)

Every weapon profile now has its own `rest`, with a `standing` mode (on
foot) and a `mounted` mode (seated). Each mode gives:
- **`idle`, `walk`, `run` carries:** where the carrying palm goes and how
  the weapon is turned. They blend with the gait as the clips blend (a
  missing one falls back to the slower one).
- **`support`:** where the other hand goes:
  - `horn`: on the saddle horn (seated);
  - `weapon`: on the weapon's support grip (two-handed carry);
  - `free`: left to the clip.
- **`elbow` and `support_elbow`:** where the elbows point, as poles in the
  chest's frame. Without them the carrying elbow keeps the clip's bend.
- **`sway`:** the breath lift and the stride sway of the carrying hand.

Carries are written in the new `pelvis` frame: the pelvis joint turned with
the chest (`chest_frame`: +X left, +Y up the spine, +Z forward). It stands
the same way seated and standing. The pelvis bone and its sockets do not:
they tilt with each clip, which turned the first standing bow carry
face-down.

| Weapon | On foot | Mounted |
|---|---|---|
| Carbine (`long`) | Both hands at a low port: the grip at the right hip, the muzzle 65° to the left and 12° up, the forend in the left hand before the belly | Upright on the right thigh: the butt by the hip, the muzzle 70° up and 8° out, the left hand on the horn |
| Musket (`long`, longer) | Same carry, turned 68° to keep the longer barrel off the legs | Upright, 72° up |
| Blunderbuss (`long`, short and heavy) | Same carry, 60° to the left | Leaning forward more (62° up), the flared muzzle away from the face |
| Crossbow | Both hands at a low port, carried further forward (its tiller is short): 58° to the left, 8° up | On the right thigh, prod pointing out (55° from ahead) and down, away from the body and the mount's neck |
| Pistol | One hand at the right side, muzzle to the ground | By the right hip, pointing out and down |
| Bows | Lowered in the left hand beside the thigh, out from the trunk, the top limb leaning slightly outward | Upright at the left thigh (the rest fix carry) |

Walk and run carries:
- **Long guns and crossbow:** raise the muzzle 4° more at a walk and 10°
  more at a run (the carbine reaches 22° up, turned 60°).
- **Bows:** pitch forward with the arm's swing.

The stride sway follows the gait's phase:
- across at the stride, a bob at twice the stride, a forward swing;
- a run bobs 1.6× and swings 0.6× as much;
- a slow drift keeps an idle hand from freezing.

The breath lift rides the living breath (`Living::breath`: depth × effort ×
life), so it calms with rest and deepens after a run.

### The states the brief names

| State | What the explorer does |
|---|---|
| Rest, unarmed | On foot, the idle clip. Mounted, the left hand on the horn. |
| Rest, weapon equipped | The weapon's own carry (table above). |
| Walk, run | The walk and run carries, blended with the gait, with the stride sway. |
| Mounted travel | The seated carry while the mount walks and runs (`ride_walk`, `ride_run`), swaying at the mount's stride. |
| Preparing a shot, aim | The existing combat strokes, unchanged. The carry eases out as a stroke starts. |
| Return to rest | The carry eases back in, and the support palm travels to its rest hold (the rest fix's handover). |
| Weapon stowed | The existing sling on the back while mounting or dismounting. The carry lets go at once and the climb clip drives the arms. |

### Arm clearance (`ik/arm_clearance.rs`)

**Volumes.** Each arm is checked against simplified capsules:
- the body's clearance proxies: thorax, abdomen, the pelvis across both hip
  joints, neck and head;
- the other arm: its shoulder, its upper arm, and the near half of its
  forearm;
- the mount's torso and its new neck capsule, measured per family from the
  bind pose (raptor, carnotaurus, ankylosaurus).

**Segments measured.**
- The upper arm from 30 % of its length to the elbow, and the forearm from
  the elbow to 75 % of its length, so the elbow and forearm count, not only
  the hand.
- The hand and wrist are left out. Hands may rest on the horn, the weapon
  or the thigh: those are intentional contacts.

**Allowances.** Each region allows a little contact, because flesh meets
flesh: thorax and abdomen 30 mm, pelvis 35 mm, shoulder and arm 15 mm, neck
and head 5 mm, mount 10 mm. They are calibrated so the clips' own relaxed
arms read clear: a hanging arm reads −4 to 0 mm.

**What a contact changes.** In the arm solve (`arm::reach_palm`) the
measured depth is a smooth cost added to the existing elbow swivel ×
grip roll search:
- The search is branch-and-bound. A candidate whose wrist cost alone cannot
  win is not measured, and a test checks that it finds the same best
  candidate as measuring every one.
- The best candidate's grid neighbours are always measured, for the soft
  minimum that keeps the choice smooth.

**Fallbacks**, each limited, with hysteresis and smoothing:
1. Elbow swivel within the existing ±60° of the pole.
2. A shoulder shrug: the clavicle rises at most 0.12 rad and comes forward
   0.08 rad. It starts at 5 mm of depth, reaches full at 35 mm, rises at
   2.5/s and falls at 1.2/s, and lets go only once the arm is 10 mm clear.
3. A rest carry shift: up to 5 cm at 0.12 m/s, back once 10 mm clear.
4. The weapon at rest is pushed out of the trunk, the legs and the mount,
   at most 8 cm.

**What it preserves:**
- Bone lengths (the solve never stretches; tests check the lengths).
- The wrist's anatomical range and the arm's configuration memory, so the
  elbow does not flip.
- The hand on its grip.

**Cost.**
- No raycasts, no triangles, no physics: about 14 capsule–segment distances
  per measured candidate.
- Clavicles joined the animation-LOD cache chain, so a cached frame replays
  the shrug.
- At the far LOD nothing rests posed.

## Method

- **Pose Lab `--play`:** a standing subject driven as play drives the
  on-foot rider. The gait comes from the clip (`idle`, `walk`, `run`).
- **Pose Lab `--mount raptor_forest`:** the seated rider; the mount walks
  and runs with `ride_walk` and `ride_run`.
- **Reports** add `arm_clearance` (per arm: depth past the allowance, and
  the region), `shrug`, `gait`, the mount's neck, and the rest carry's
  palm miss and turn.
- **`tools/assets/previews/rest_poses.py`:** every weapon and unarmed, on
  both bodies (`human_base`, `relic_scout`):
  - both modes, idle, walk and run;
  - three views, plus an overlay;
  - returns to rest 100, 250 and 500 ms after an aim.
- **`tools/assets/previews/rest_clearance.py` (Blender):** the skinned mesh
  of each frame, measured vertex by vertex: the arms against the body, the
  weapon against the body, everything against the mount's capsules, and the
  weapon's gap to the face and to the ground.
- **Carry choice:** the two-handed and seated carries were picked from
  small sweeps through `TBG_PRESENTATION_DIR` (no rebuild): yaw, pitch,
  roll and elbow pole, ranked by the client's own clearance and the elbows'
  positions, then viewed.

## Results

Linux, Pose Lab on release builds of the final pose code, mesh probe on
the skinned mesh. Depths are how far past the skin a vertex sits, in mm; arms count
the upper arm, forearm, hand and fingers (the first 10 cm from the
shoulder joint left out, where the arm joins the trunk). The weapon is
measured against the whole body, its own hands included, so a grip in its
fist reads a few mm.

### Two-handed carries on foot are a low port

The first two-handed carries pointed the muzzle 22° down. The mesh showed
the stock rising 19–25 mm through the carrying right forearm, on every
long gun and the crossbow, on both bodies:
- An aim, measured the same way, reads 0 mm.
- The right forearm comes to the grip from below and behind, and a
  muzzle-down carry lifts the butt into it.
- Elbow poles and roll did not move it: 21.5–24.3 mm across seven
  candidates.
- Raising the muzzle to level or above did: 0 mm from level to 25° up.

The carries are now a low port, 12° up at rest. The crossbow's tiller is
short, so at the low port its left upper arm pressed into the chest
(20–27 mm). Carried 6 cm further forward, turned 58°, with the support
elbow further out, it reads 8.8 mm at idle.

Seated, the crossbow's butt sat 17.6–21 mm in the right hip. Turned out
to 55° from ahead, it reads 0.4 mm (`human_base`) and 1.5 mm
(`relic_scout`).

![Before and after: the carbine's carrying hand](media/origins-rest-poses-and-arm-clearance/05-low-port-before-after.jpg)

### Mesh probe

234 frames on both bodies, measured on the skinned mesh. Overlay frames
repeat the idle pose and are left out. Every capture drew at least 20
frames, and each image comes from the same run as its report.

The 114 captures whose carries changed last (long guns and crossbow on
foot, crossbow seated) were redone on the final pose code. The others come
from the same pose code before that last data change, which did not touch
them.

Unarmed on foot runs no rider IK, so it has no pose report to probe; its
images are in sheet 01. A region is named where an arm or the weapon
passes 15 mm.

#### human_base: rest (idle, walk, run; worst of the frames, mm)

| Weapon | Mode | Frames | Left arm | Right arm | Weapon into body | Weapon / arms into mount | Weapon to face (m) |
|---|---|---|---|---|---|---|---|
| Carbine | standing | 5 | 13.1 | 0.0 | 5.8 | – | 0.21 |
| Carbine | seated | 5 | 2.9 | 5.9 | 0.0 | 0.0 / 0.0 | 0.26 |
| Musket | standing | 5 | 12.4 | 0.0 | 1.3 | – | 0.20 |
| Musket | seated | 5 | 2.9 | 4.6 | 0.0 | 0.0 / 0.0 | 0.27 |
| Blunderbuss | standing | 5 | 18.0 (trunk) | 0.0 | 7.6 | – | 0.22 |
| Blunderbuss | seated | 5 | 2.9 | 6.1 | 0.0 | 0.0 / 0.0 | 0.31 |
| Crossbow | standing | 5 | 16.6 (trunk) | 0.0 | 3.8 | – | 0.31 |
| Crossbow | seated | 5 | 2.9 | 0.0 | 0.4 | 0.0 / 0.0 | 0.40 |
| Pistol | standing | 5 | 38.7 (leg_l) | 0.0 | 1.2 | – | 0.46 |
| Pistol | seated | 5 | 2.9 | 6.0 | 1.2 | 0.0 / 0.0 | 0.50 |
| Bow | standing | 5 | 3.2 | 0.0 | 0.2 | – | 0.38 |
| Bow | seated | 5 | 0.0 | 0.0 | 0.2 | 0.0 / 0.0 | 0.22 |
| Longbow | standing | 5 | 10.3 | 0.0 | 0.2 | – | 0.35 |
| Longbow | seated | 5 | 0.0 | 0.3 | 0.4 | 0.0 / 0.0 | 0.28 |
| Unarmed | seated | 5 | 2.9 | 0.0 | – | – / 0.0 | – |

#### human_base: return to rest after an aim (worst, mm, at +100 / +250 / +500 ms)

| Weapon | Mode | Left arm | Right arm | Weapon into body | Weapon into mount |
|---|---|---|---|---|---|
| Carbine | standing | 31.9 / 6.6 / 5.4 | 0.0 / 0.0 / 0.0 | 1.4 / 4.4 / 5.9 | – |
| Carbine | seated | 15.4 / 0.0 / 1.3 | 0.0 / 4.4 / 5.8 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Musket | standing | 31.5 / 9.0 / 7.9 | 0.0 / 0.0 / 0.0 | 8.7 / 0.0 / 1.4 | – |
| Musket | seated | 14.2 / 0.0 / 0.9 | 0.0 / 3.7 / 4.6 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Blunderbuss | standing | 38.2 / 14.0 / 9.1 | 0.0 / 0.0 / 0.0 | 0.0 / 7.0 / 7.6 | – |
| Blunderbuss | seated | 20.2 / 0.0 / 0.9 | 0.0 / 0.0 / 5.7 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Crossbow | standing | 31.6 / 20.0 / 11.0 | 0.0 / 0.0 / 0.0 | 10.9 / 2.1 / 4.4 | – |
| Crossbow | seated | 22.1 / 0.0 / 0.6 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.3 | 0.0 / 0.0 / 0.0 |
| Pistol | standing | 65.6 / 62.8 / 54.9 | 0.0 / 0.0 / 0.0 | 3.9 / 1.6 / 1.3 | – |
| Pistol | seated | 13.6 / 0.0 / 0.3 | 0.0 / 2.4 / 6.2 | 3.9 / 1.7 / 1.3 | 0.0 / 0.0 / 0.0 |
| Bow | standing | 0.0 / 6.2 / 5.0 | 0.0 / 0.0 / 0.0 | 2.5 / 0.6 / 0.2 | – |
| Bow | seated | 0.0 / 0.0 / 0.0 | 1.4 / 0.0 / 0.0 | 2.8 / 0.5 / 0.2 | 69.7 / 0.0 / 0.0 |
| Longbow | standing | 0.0 / 10.6 / 10.6 | 0.0 / 0.0 / 0.0 | 4.4 / 0.1 / 0.0 | – |
| Longbow | seated | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 3.3 / 0.0 / 0.0 | 14.7 / 0.0 / 0.0 |

#### relic_scout: rest (idle, walk, run; worst of the frames, mm)

| Weapon | Mode | Frames | Left arm | Right arm | Weapon into body | Weapon / arms into mount | Weapon to face (m) |
|---|---|---|---|---|---|---|---|
| Carbine | standing | 5 | 0.0 | 0.0 | 5.6 | – | 0.20 |
| Carbine | seated | 5 | 0.0 | 0.0 | 0.0 | 0.0 / 0.0 | 0.26 |
| Musket | standing | 5 | 0.0 | 0.0 | 1.6 | – | 0.18 |
| Musket | seated | 5 | 0.0 | 0.0 | 0.0 | 0.0 / 0.0 | 0.28 |
| Blunderbuss | standing | 5 | 0.0 | 0.0 | 5.5 | – | 0.21 |
| Blunderbuss | seated | 5 | 0.0 | 0.0 | 0.0 | 0.0 / 0.0 | 0.30 |
| Crossbow | standing | 5 | 0.0 | 0.0 | 4.5 | – | 0.29 |
| Crossbow | seated | 5 | 0.0 | 0.0 | 1.5 | 0.0 / 0.0 | 0.37 |
| Pistol | standing | 5 | 48.4 (leg_l, trunk) | 0.0 | 1.9 | – | 0.44 |
| Pistol | seated | 5 | 0.0 | 0.0 | 1.9 | 0.0 / 0.0 | 0.47 |
| Bow | standing | 5 | 2.2 | 0.0 | 3.1 | – | 0.37 |
| Bow | seated | 5 | 0.0 | 0.0 | 1.5 | 0.0 / 0.0 | 0.31 |
| Longbow | standing | 5 | 5.9 | 0.0 | 2.3 | – | 0.34 |
| Longbow | seated | 5 | 0.0 | 0.0 | 0.2 | 0.0 / 0.0 | 0.28 |
| Unarmed | seated | 5 | 0.0 | 0.0 | – | – / 0.0 | – |

#### relic_scout: return to rest after an aim (worst, mm, at +100 / +250 / +500 ms)

| Weapon | Mode | Left arm | Right arm | Weapon into body | Weapon into mount |
|---|---|---|---|---|---|
| Carbine | standing | 18.8 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 4.4 / 4.2 / 5.4 | – |
| Carbine | seated | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 1.1 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Musket | standing | 20.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 1.6 | – |
| Musket | seated | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.1 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Blunderbuss | standing | 22.7 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 4.0 / 5.8 | – |
| Blunderbuss | seated | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 |
| Crossbow | standing | 22.9 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 2.7 / 2.9 / 4.7 | – |
| Crossbow | seated | 3.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 0.0 / 0.4 / 1.5 | 0.0 / 0.0 / 0.0 |
| Pistol | standing | 65.2 / 65.2 / 62.1 | 0.0 / 0.0 / 0.0 | 4.6 / 2.3 / 1.9 | – |
| Pistol | seated | 9.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 4.5 / 2.3 / 1.9 | 0.0 / 0.0 / 0.0 |
| Bow | standing | 0.0 / 0.0 / 1.4 | 0.0 / 0.0 / 0.0 | 2.9 / 3.0 / 2.5 | – |
| Bow | seated | 0.0 / 0.0 / 0.0 | 0.0 / 0.0 / 0.0 | 4.4 / 2.8 / 1.5 | 136.6 / 0.0 / 0.0 |
| Longbow | standing | 0.0 / 4.8 / 6.1 | 0.0 / 0.0 / 0.0 | 1.4 / 3.7 / 2.9 | – |
| Longbow | seated | 0.0 / 0.0 / 0.0 | 59.7 / 50.0 / 0.0 | 1.2 / 2.6 / 0.3 | 40.9 / 0.0 / 0.0 |

Reading the tables:
- **On foot, two-handed:**
  - The right (carrying) arm reads 0.
  - The weapon into the body is at most 7.6 mm: the support fingers
    around the forend. With the muzzle down it was 19–25 mm.
  - The support arm rests 5–9 mm into the side of the chest at idle on
    `human_base`. A run frame reaches 12–18 mm, with at most 2 vertices
    past 15 mm. `relic_scout` reads 0.
- **Seated:** every arm reads at most 6.1 mm, and the weapon at most
  1.9 mm. Nothing enters the mount at rest.
- **Bows:**
  - At rest: arms at most 10.3 mm, the bow at most 3.1 mm.
  - On the mount: 0 mm at rest. 70 mm (`human_base`) and 137 mm
    (`relic_scout`) at +100 ms of a return, clear by +250 ms.
- **The pistol on foot:** the left hand (see *Limits*).
- **Weapon to face:**
  - At least 0.18 m everywhere, on both bodies.
  - The low port brings the muzzle line closest: 0.18–0.22 m on foot.
  - Seated long guns keep at least 0.26 m.

### Visual check

Every weapon and unarmed was viewed on both bodies, standing and seated:
idle, walk, run, three views of idle, the bones-and-volumes overlay, and
the returns to rest.

![Standing rest, human_base](media/origins-rest-poses-and-arm-clearance/01-standing-rest-human_base.jpg)
![Seated rest, human_base](media/origins-rest-poses-and-arm-clearance/02-seated-rest-human_base.jpg)
![Rest, relic_scout](media/origins-rest-poses-and-arm-clearance/03-rest-relic_scout.jpg)
![Walk and run, human_base](media/origins-rest-poses-and-arm-clearance/04-gait-human_base.jpg)
![Returns to rest after an aim](media/origins-rest-poses-and-arm-clearance/06-return-to-rest.jpg)

### Rider IK cost

`perf.ik_us` is the whole rider IK system's time per frame, with one
local rider. The lab averages it over the frames where every support
hand chain is active, so the standing bow (no support hand) has no
sample.

Method: release builds, Pose Lab under Xvfb, three runs each,
alternated between the builds. The machine was loaded by other work
(load 6–8, a mesh probe running alongside), so these are a relative
comparison, not a frame-rate measurement.

| Scenario | Rest fix build (`57e0322a`) | This build |
|---|---|---|
| Seated, carbine, idle | 34 µs (27–38) | 139 µs (121–159) |
| Seated, bow, idle | 81 µs (70–101) | 142 µs (135–149) |
| Seated, mount walking, carbine / bow | not measured | 137 / 146 µs |
| On foot, walking, carbine | not measured (no `--play`) | 139 µs (122–155) |

So the rest carry on both arms and the arm clearance add about 60–105 µs
per frame for the local rider. That is about 1.7 % of a 120 FPS frame
(8.3 ms).

Not measured:
- many riders at once;
- the lower animation LODs, which solve less often (the far LOD has no
  rest carry);
- frame rate on the GPU-presented display.

The 120 FPS target is not claimed.

### Limits

- **The free left hand on foot (pistol, unarmed).** At idle the `idle`
  clip's own left hand rests 38–48 mm into the left thigh, and 55–65 mm in
  the return from an aim, which reuses that clip. Unarmed shows the same
  hand with no IK running, so it predates this branch. The arm guard only
  acts on arms the IK solves, and a free arm is left to its clip.
  Follow-up: correct the clip's left hand, or give the free hand a rest
  hold.
- **Returns to rest, about 100 ms in.**
  - The support arm creases into the side of the chest: on foot 32–38 mm
    on `human_base` and 19–23 mm on `relic_scout`; seated 14–22 mm on
    `human_base`.
  - Seated, the bow's lower limb passes through the mount (70 mm on
    `human_base`, 137 mm on `relic_scout`).
  - On `relic_scout`, the longbow's right forearm crosses the trunk
    (60 mm at +100 ms, 50 mm at +250 ms) during the hand-over to the horn.
  - All are clear, or back to their rest values, by +500 ms.
- **The low port's support arm** creases into the side of the chest on
  `human_base` (the upper arm): 5–9 mm at idle, 12–18 mm in a run frame.
  `relic_scout` reads 0.
- **The muzzle at the low port** passes 0.18–0.22 m from the face (the
  muzzle-down carry kept 0.27–0.29 m).
- **Not captured:**
  - remote riders and the lower animation LODs;
  - the carnotaurus and ankylosaurus saddles;
  - a moving mount in play (only the Pose Lab's mount walk and run);
  - the stowed weapon (the Pose Lab has no mount or dismount).
- **Windows is pending** in the contract; the web phase is deferred.

### Checks

- **Ran:**
  - `cargo build --release -p tbg-world-client --bin tbg-world-client`
    under the shared lock with 2 jobs: 0 warnings. This is the final
    build, with the lab capture fix.
  - `cargo check -p tbg-world-client --lib --tests`: 0 warnings.
  - `cargo fmt -p tbg-world-client --check` and `git diff --check`.
  - Five small carry sweeps (4 to 12 candidates each) through
    `TBG_PRESENTATION_DIR`.
  - Captures:
    - 276 reports with their images;
    - the mesh probe on 234 frames;
    - 24 IK cost runs.
- **Queued for consolidation, not run** (minimal validation policy):
  - `cargo test -p tbg-world-client --lib -- game::ik`: the arm guard
    volumes, the guarded swivel, the search bound, every right-handed
    rest carry clear of the trunk, the sway and shift, and the rest fix's
    tests.
  - `cargo test -p tbg-world-client --lib -- game::presentation`: every
    weapon rests its own way, seated and standing, including the low port
    and the face gap.
  - `cargo test -p tbg-world-client --lib -- game::living`: the breath
    the sway rides.
- **Not verified:** Windows, the web phase, and the cases listed under
  *Limits*.
- **Not deployed.**
