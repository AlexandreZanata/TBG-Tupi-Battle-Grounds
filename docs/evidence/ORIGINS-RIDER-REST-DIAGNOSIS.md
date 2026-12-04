# Origins mounted rest pose: arms inside the torso (diagnosis and baseline)

Branch `phase/origins-rider-rest-diagnosis`, stacked on
`phase/origins-weapon-contact-v2` (PR #149) at `ebd5cf9b`. Linux is the
visual reference.

This stage is **diagnosis only**:
- No pose, solver, profile, asset or combat logic changed.
- What it adds:
  - Pose Lab tooling to seat a rider on a mount.
  - A clearance overlay.
  - Two offline tools: the capture driver and the mesh probe.
  - This document.
- One code change sits on the game path: the saddle-horn elbow pole, an
  inline vector, became the named constant `SADDLE_ELBOW_POLE` with the same
  value, so the lab overlay draws the exact vector the solver uses.

The report named scenes 3 and 4 of attached images. Those images did not
reach this session, so the scenes were reproduced instead:
- Rider: the explorer (`human_base`, and `relic_scout` as a second body),
  seated on `raptor_forest` with its fitted saddle.
- Pose: at rest, holding one weapon of each family.
- Driven exactly as `riders::pose` drives the local rider.

## Reproduce

```bash
python3 tools/assets/previews/rest_baseline.py --client target/release/tbg-world-client \
    --out /tmp/rest --character human_base --character relic_scout
blender -b --factory-startup -t 2 --python tools/assets/previews/rest_clearance.py -- \
    /tmp/rest/*-rest-left.json /tmp/rest/*-bare-left.json --table /tmp/rest/probe.md
```

One frame by hand, with the bones, sockets and clearance capsules drawn
through the model:

```bash
tbg-world-client --asset-lab --asset-root assets --asset human_base --animation ride_idle \
  --mount raptor_forest --attach weapon_right=carabina_explorador --skeleton --sockets --volumes \
  --camera-target 0.0,1.7,0.1 --camera-yaw 1.5708 --camera-pitch 0.12 --camera-distance 2.0 \
  --no-panel --capture rest-left.png --report rest-left.json
```

The overlay colors:
- trunk capsules red, arm capsules cyan, thigh capsules green;
- weapon capsules orange, the mount's torso capsule tan;
- bones yellow, every socket as RGB axes;
- the support hand's goal is the magenta sphere, and the magenta arrow from
  the left elbow is `SADDLE_ELBOW_POLE`.

## What drives each arm at rest

| | Right arm (carries long guns, pistol, crossbow) | Left arm (support; carries the bow) |
| --- | --- | --- |
| Clip | `ride_idle` (weapon layers `ride_aim`, `ride_shoot` and `ride_reload` fade out at 26/s) | `ride_idle` |
| IK at rest | none: without a stroke `solve_rider_ik` touches only the legs and the left arm (`UNPOSED_JOINTS`) | `OffhandTarget::SaddleHorn` at weight 0.85 (`riders/pose.rs`): `hand_ik::saddle_horn`, the legacy position-only two-bone chain (`math::apply_two_bone_chain`) |
| Elbow pole | from the clip | `chest.rotation() * SADDLE_ELBOW_POLE`, a fixed vector in the `spine_03` frame |
| Wrist | the clip's | the clip's local angle: the chain rotates only the upper arm and forearm |
| Body clearance | none for arms (`ik/volumes.rs`: arms are "checked offline, not pushed against at runtime") | none |
| Weapon | in its carrying socket (`equip.rs`); it goes on the back only while mounting or dismounting | the bow, in the left hand |

`aim_upper_body` is idle at rest: its yaw and pitch decay to zero. The
weapon-led pose (`stance`, `weapon_pose`, `arm::reach_palm`) runs only while
a stroke is live or fading.

## Measurements

Measured on the skinned mesh by `rest_clearance.py`:
- **Arm depth:** each arm's vertices against the rest of the body. The
  first 10 cm from the shoulder joint are left out, where the sleeve meets
  the trunk.
- **Elbow geometry:** read in the chest frame.
- **Weapon depth:** the held weapon's vertices against the body.

Same pose for every weapon family (identical within 0.1 mm across five
captures per body):

| Rest on the raptor | Left arm into the trunk | Left-arm vertices > 15 mm deep | Sinking part | Left elbow from the midline (shoulder at 19.1 cm / 17.6 cm) | Left elbow bend vs straight out to its side | Right arm into the body |
| --- | --- | --- | --- | --- | --- | --- |
| `human_base`, as played | **88.1 mm** | 258 | forearm 88 mm, upper arm 72 mm | 6.5 cm | 96° | 0 mm |
| `human_base`, clip only (`--offhand none`) | 4.0 mm | 0 | — | 20.0 cm | 47° | 0 mm |
| `relic_scout`, as played | **79.1 mm** | 181 | forearm | 4.1 cm | 96° | 0 mm |
| `relic_scout`, clip only | 11.2 mm | 0 | — | 18.8 cm | 47° | 0 mm |

Positions on `human_base` (world meters; the rider faces +Z; +X is the
rider's left):
- The saddle horn socket is at (0.000, 1.621, 0.012): on the midline, at
  pelvis height, 16 cm in front of the pelvis.
- The clip alone leaves the left palm 3.1 cm from the horn, with the elbow
  hanging under the shoulder.
- The IK moves the palm by those 3–4 cm (weight 0.85 leaves 3.8 cm), but it
  rebuilds the elbow plane from the pole:
  - the elbow lands 10 cm behind the chest and 13 cm toward the midline;
  - from the left shoulder, the upper arm then points medially, down and
    back, which no shoulder can reach without passing through the trunk.

Fade from a stroke to rest:
- **Setup:** `--stroke aim:2` or `reload:1`, let go at 0.6 s; front-3/4
  capture.
- **What one frame after the release shows:**
  - The support palm jumps **50–81 cm** and its elbow 38–54 cm, about
    30–48 m/s.
  - The left arm is already 65–88 mm inside the torso.
  - The right arm is still 71–79 % in the weapon pose and reaches the clip
    only about 250 ms later.

| Weapon held at rest | Into the body | Notes |
| --- | --- | --- |
| Carabina, pistol, besta (right hand) | 6.6–9.7 mm into the carrying arm or the right thigh | resting contact, the weapon in the clip's hand |
| Arco do Explorador (left hand), as played | 11.5 mm (`human_base`, left thigh), **26.6 mm** (`relic_scout`, trunk) | the horn IK drags the bow hand to the horn; the bow lies across the lap and the raptor's neck |
| Arco do Explorador, clip only | **51.2 mm** into the right thigh (`human_base`) | the clip has no bow-specific rest |

The support and carrying hands never collide at rest: the hands are 21.5 cm
apart as played and 25.9 cm in the clip.

## Root causes

1. **The saddle-horn elbow pole has its lateral sign mirrored.**
   - **Primary cause.**
     - Measured on the rig: `spine_03`'s local +X points backward, +Y up
       and **+Z to the rider's left**.
     - `SADDLE_ELBOW_POLE = (0.62, -0.58, -0.45)` therefore points back,
       down and toward the rider's *right*: across the body for the left
       arm.
     - In world space it lies 118° from the left arm's outward direction
       and 70.7° from the bend the clip gives the same elbow.
   - **History.** The vector came in with `8de07898` (2026-12-01, per-mount
     hand IK), with the same sign convention as that commit's former forend
     pole `(0.45, -0.82, -0.35)`, which reached in front of the chest.
   - **Controlled experiment** (a throwaway build with only the Z sign
     mirrored to `+0.45`; not committed):
     - The left elbow returns to 18.3 cm / 17.5 cm from the midline, under
       the shoulder.
     - The bend comes to 56° from outward.
     - Depth falls from 88 to 38 mm and from 79 to 30 mm.
     - Vertices deeper than 15 mm fall from 258 to 41 and from 181 to 30.
     - Captures are in `01-cause-isolation-human_base.jpg` and
       `02-overlay-bones-sockets-volumes.jpg`.
2. **The horn hold is a position-only legacy chain on a point at the
   body's midline.**
   - Even with the corrected pole, the forearm stays 30–38 mm in the lower
     belly.
   - `saddle_horn` drives the palm socket's origin onto the horn's origin,
     at pelvis height and 16 cm in front of the pelvis.
   - The path has none of what the weapon path got in V2:
     - no palm orientation goal (the palm faces wherever the swung forearm
       points it);
     - no anatomical wrist range;
     - no elbow hinge limits or arm memory;
     - no clearance for an arm against the trunk.
   - The `ride_idle` clip alone stops 3 cm short of the horn with no
     penetration. The palm should rest on top of the horn rather than at
     its origin.
3. **The switch between the forend and the horn happens in a single frame
   at full weight.**
   - `riders::pose` swaps `offhand_target` from `WeaponForend` to
     `SaddleHorn` the frame the aim, shot or reload ends.
   - `offhand_weight` only eases from 1.0 toward 0.85 (14/s): it never goes
     through zero, so the hand teleports between targets.
   - The solver changes too, from `arm::reach_palm` (with arm memory) to
     the legacy chain, so the elbow plane flips with it.
   - The other arm fades on other clocks:
     - the weapon-led arm pose fades at 16/s and snaps off below 0.02
       (about 245 ms);
     - the clip's weapon layers fade at 26/s;
     - the aim offset decays at 13/s.
   - The two arms are therefore out of step for a quarter of a second after
     every shot.
   - The reverse swap (horn → forend on aim start) is equally instantaneous.
4. **For a left-handed weapon, the horn IK drives the carrying hand.**
   - `saddle_horn` always solves `upperarm_l`/`forearm_l`, whatever the
     weapon's `primary_hand`.
   - With a bow, the hand that carries the weapon is pulled onto the
     saddle, and the bow with it: across the lap and into the trunk of the
     slimmer `relic_scout`.
   - This is the one place the support role and the carrying role collide.
5. **There is no rest carry for an unused weapon.**
   - The weapon stays in the hand the clip leaves at the hip.
   - Long guns, the pistol and the crossbow rest in plausible contact
     (≤ 10 mm).
   - The bow has no rest pose of its own: with the clip alone its limb
     crosses the right thigh by 51 mm.

### Ruled out

- **The right (carrying) arm.** 0 mm in every capture; the clip's right
  arm is sound.
- **The `ride_idle` animation from the Asset Factory.** ≤ 4 mm on
  `human_base` and ≤ 11 mm on `relic_scout`, with no vertex deeper than
  15 mm.
- **Arm lengths.** The chain measures the live bones. The horn is at 83 %
  of the arm's reach, inside the solver's clamp, so the arm neither
  stretches nor folds flat.
- **The clavicle and the shoulder girdle.** The rest IK does not touch them.
- **The saddle and seat sockets.** The rider sits where play seats it
  (`seat_offset - SEAT`). The horn socket is at a plausible place; only
  the way the palm is put on it (cause 2) is wrong.

## Fix directions (next stage, not implemented)

1. **Correct the pole.** Mirror its lateral sign, or better, take the bend
   from the clip's own elbow (pose-preserving) with the pole only as a
   tie-breaker. The experiment above measures the sign fix alone.
2. **Use the V2 arm solver for the horn.** Move the horn hold onto
   `arm::reach_palm`:
   - a palm frame on top of the horn (a `body.`-style key with `normal` and
     `fingers`, or an offset socket);
   - the wrist range;
   - arm memory.
   - Add arm-vs-trunk capsules from `proxies.json` to the support arm's
     check.
3. **Hand over between the forend and the horn the way V2 hands over
   between holds.**
   - Fade the support weight through zero, or carry the palm along the V2
     transfer arc.
   - Time the swap on the same clock as the weapon-led arm's fade-out.
4. **Mirror or skip the horn hold for left-primary weapons.** Either put
   the free right hand on the horn, or keep the bow hand on the clip with a
   bow rest pose.
5. **Give each weapon family a mounted rest carry.** Mainly the bow: its
   carry belongs in the weapon profile, the same data that already holds
   `stow`.

## Baseline

- **Size:** 224 captures, 112 per body.
  - Every weapon family at `rest` from 6 views, 3 of them also with the
    overlay.
  - `bare` (clip only) from 3 views, one also with the overlay.
  - `unarmed` from 3 views, one also with the overlay.
  - 14 fade frames per weapon: aim and reload, at −50, +17, +50, +100,
    +200, +400 and +1000 ms.
- **Mesh probe:** run on the 130 measurement frames: each scenario's left
  view and every fade frame.
- **Kept outside git:** the full set of PNG and report files, in the QA rig.
  It is regenerated by the two commands under *Reproduce*.
- **Committed sheets** in
  [media/origins-rider-rest-diagnosis](media/origins-rider-rest-diagnosis/):
  - `01-cause-isolation-human_base.jpg`: as played, clip only and the pole
    experiment, from the left, front 3/4 and chase cameras.
  - `02-overlay-bones-sockets-volumes.jpg`: bones, sockets and capsules,
    as played and in the experiment.
  - `03-rest-all-weapons-<body>.jpg`: the four weapon families at rest, for
    each body.
  - `04-fade-to-rest-<weapon>.jpg`: the support hand's one-frame jump after
    an aim and after a reload.

## Limits of the reproduction

The Pose Lab seats the rider as play does but leaves out:
- secondary motion (seat bob and turn lean);
- a moving mount (only `idle`; no walk or run strides);
- the weapon clip layers during a fade. Only `ride_idle` plays under the
  fading weapon-led pose, so the right arm's fade differs from play by
  those layers. The left arm's jump does not depend on them.

Coverage gaps:
- Only `raptor_forest` at scale 1 was captured. The horn and pole logic is
  the same for every family, but carnotaurus and ankylosaurus saddles were
  not measured.
- Capture timing follows real frame time, so fade frames land within one
  frame of the nominal millisecond. Each report records the weights it was
  taken at.
- The owner's scene 3 and 4 images were not available for a side-by-side
  check.

Platforms: Windows is pending, and the web phase is deferred. This stage
changes no in-game presentation.

## Checks run

- **Builds:** `cargo build --release -p tbg-world-client --bin tbg-world-client`
  under the shared lock, with 2 jobs:
  - the diagnosis build;
  - the throwaway experiment build, with its source restored.
- **Formatting:** `cargo fmt -p tbg-world-client`.
- **Captures:** `rest_baseline.py` for both bodies (224/224 reports) and for
  the pole experiment (36/36).
- **Mesh probe:** `rest_clearance.py` on the 130 baseline measurement
  frames and the 4 experiment frames.
- **Not run:** no `cargo test`, following the minimal validation policy.
  The changes are Pose Lab tooling, plus one constant extraction that keeps
  its value.
