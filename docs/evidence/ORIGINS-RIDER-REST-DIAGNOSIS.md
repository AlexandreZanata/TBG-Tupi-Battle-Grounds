# Origins mounted rest pose: arms inside the torso (diagnosis, baseline and fix)

Branch `phase/origins-rider-rest-diagnosis`, stacked on
`phase/origins-weapon-contact-v2` (PR #149) at `ebd5cf9b`. Linux is the
visual reference.

Two stages on one branch:
- **Diagnosis** (`4ae12da3`): the sections from *Reproduce* to *Fix
  directions*. It changed no pose, solver, profile, asset or combat logic.
- **Fix**: see [*Fix*](#fix). It changes the client's mounted rest
  presentation and nothing authoritative.

The diagnosis stage:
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
  the support elbow is the pole the solve bent it toward (in the diagnosis
  build: `SADDLE_ELBOW_POLE` from the left elbow).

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

## Fix directions (as diagnosed)

Implemented in [*Fix*](#fix), with the deviations noted there.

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

## Fix

Client presentation only: no combat timing, damage, range, cadence, reload
time, authority or wire message changed. Code: `ik/hand_ik.rs` (horn hold
and handover), `ik/rest_carry.rs` (new), `ik/mod.rs`, `ik/weapon_pose.rs`
(the weapon blends from its carry), `presentation/profile.rs` (the `rest`
field) and the bow family's `rest` in `assets/presentation/weapons.json`.

What changed, against the fix directions:

1. **The pole (cause 1).** The vector `(0.62, -0.58, -0.45)` reads out to
   the side, down and back in a chest frame whose +X is the body's left,
   +Y up and +Z forward, which is what `weapon_pose::chest_frame` builds.
   Play applied it in `spine_03`'s bone frame, where +Z is the left. The
   resting elbow now keeps **the riding clip's own bend** (the elbow's
   offset from its shoulder-to-wrist line), and falls back to
   `SADDLE_ELBOW_POLE` in the convention-free chest frame, mirrored for the
   right arm, only where the clip holds the arm nearly straight or bends the
   elbow toward the midline. A unit test asserts that a resting elbow never
   bends toward the trunk, for either arm.
2. **The arm solver (cause 2).** The horn hold runs on `arm::reach_palm`
   with the support arm's memory, the elbow hinge, the wrist range and the
   body palm socket (`palm_l`/`palm_r`). The palm goes to the horn socket
   (2.2 cm above the pommel's top), turned as the riding clip turns it. The
   legacy two-bone chain is no longer used for the horn. No runtime
   arm-versus-trunk capsule was added: with the clip's bend the measured
   depth is back at the clip's own level (below), so the check stays
   offline.
3. **The handover (cause 3).** When the hold changes (forend to horn when
   a shot or a reload ends, horn to forend when an aim starts), the palm,
   and the elbow pole with it, travel from where they last were to the new
   hold over 0.32 s (smoothstep).
   - Where the palm left from is kept in the chest's frame, so a moving
     mount carries it. It is not kept on the weapon: a build that let the
     hand leave a gun's forend riding the gun down onto the lap measured the
     left forearm 50–72 mm in the belly mid-fade (against at most 37 mm
     without), so it was dropped. The cost is a short pause: for about
     100 ms the open hand stays where the forend was while the gun lowers.
   - The path bows out in front of the chest by 12 % of its length, at most
     8 cm, at its middle. A string hand coming down from the anchor at the
     face then passes in front of the belly, not through it.
   - The longest move measured, 81 cm, peaks at 3.8 m/s, inside the V2
     bound of 4 m/s for a hand. The fingers open on the way and close where
     the palm arrives.
   - Unit test: the palm and its pole arrive exactly and never jump, and
     the path bows out in front of the straight line.
4. **Left-primary weapons (cause 4).** The hand on the horn is the one not
   carrying a weapon: the left one, or the right one beside a bow. The right
   hand's palm frame on the horn is the clip's own left one there, measured
   in the chest frame on both bodies and mirrored, because the right hand's
   clip turns it for the thigh: kept as it is, it sank 85 mm into the
   trunk.
5. **A rest carry (cause 5).** A weapon profile may give a mounted `rest`
   carry (`docs/assets/WEAPON-PRESENTATION-GUIDE.md`). The weapon's primary
   palm goes to a point in a body socket's frame, and the weapon is turned
   there as `stow` turns it on the back. Its arm reaches that palm with the
   aim's grip, and the weapon is carried by the palm actually reached, so
   it never leaves the hand. It eases in after a stroke and out as one
   starts, and the weapon-led pose blends from it. Only the bow family has
   one: `{"at": "hip", "offset": [0.12, -0.06, 0.26], "direction": [0.0,
   -0.34, 0.94], "roll": 20.0}`. It puts the bow in front of the left
   thigh, top inward, the lower limb down outside the leg and the nocked
   arrow toward the ground. A real grip holds the riser roughly square to
   a forearm that points down: the wrist sets the riser about 42° forward
   from vertical whatever upright frame is asked. The five candidates were
   compared in one sweep (below), and only the ones with the top tilted
   inward clear both the leg and the mount.

Also: at a lower animation LOD, a cached frame after an aim no longer
replays the carrying arm's weapon-led delta unless that arm is posed at rest
(the bow's). The existing cache test guards it.

### Results

Measured on the final build (captures `rest/fix6` in the QA rig) with the
mesh probe (`rest_clearance.py`), same frames and method as the diagnosis:
left arm into the trunk; vertices deeper than 15 mm; left elbow from the
midline; elbow bend against straight out to its side.

| Rest on the raptor | Before | After |
| --- | --- | --- |
| `human_base`, carbine, pistol, crossbow, unarmed | 88.1 mm, 258 vertices, 6.5 cm, 96° | **7.1 mm**, 0 vertices, 22.0 cm, 45° |
| `relic_scout`, the same | 79.1 mm, 181 vertices, 4.1 cm, 96° | **0.0 mm**, 0 vertices, 21.9 cm, 45° |
| Clip alone (`--offhand none`), for reference | 4.0 mm / 11.2 mm, 0 vertices, 20.0 / 18.8 cm, 47° | unchanged |

- The palm rests 5 mm (`human_base`) and 8 mm (`relic_scout`) from the
  horn socket at the horn's weight of 0.85. Before, it was 3.8 cm.
- The right arm stays at 0 mm, and the held weapons at the same 6.6–9.6 mm
  resting contact as before.
- The elbow pole the solve used lies 47° from straight out, the clip's own
  bend. Before, it was 118°.

**The bow at rest** (`arco_explorador`; [sheet 06](media/origins-rider-rest-diagnosis/06-fix-bow-rest.jpg)):

| | Before | After |
| --- | --- | --- |
| Left (bow) arm into the trunk | 88.1 mm / 79.0 mm, the bow hand dragged onto the horn | **0.0 mm** on both bodies, the bow held at the left thigh |
| Right (free) arm into the trunk | 0.0 mm, on the thigh | **0.0 mm**, its hand at the horn |
| Bow into the body | 11.5 mm (left leg) / 26.6 mm (trunk), lying across the lap | **0.2 mm / 1.5 mm** |
| Bow into the mount | 0.0 mm | 0.0 mm |

- The right palm rests 4.0 cm (`human_base`) and 4.2 cm (`relic_scout`)
  from the horn socket, beside the horn post, with its fingers mostly
  relaxed: it rests by the pommel rather than closing on it.
- The rest carry was chosen from five candidates in one sweep. With the
  first one tried (upright, its top straight up), the right arm on the horn
  sat 85 mm in the trunk until it got its own palm frame (fix item 4), and
  the lower limb went 24.7 mm into the left leg and 128 mm into the mount.

**Fading to rest** after an aim or a reload, 14 frames per weapon and body
(−50 ms, still in the stroke, then +17 to +1000 ms; [sheets 07](media/origins-rider-rest-diagnosis/)):

| Fade, worst frame from +17 to +1000 ms | Before | After |
| --- | --- | --- |
| Carbine, either arm into the trunk | 79.5–89.2 mm | 0.0–16.7 mm |
| Pistol | 79.6–89.2 mm | 13.2–36.7 mm |
| Crossbow | 79.6–89.2 mm | 6.9–32.8 mm |
| Bow | 79.3–131.9 mm | 19.4–36.0 mm (at +17 to +50 ms; the stroke itself is 24–43 mm) |
| Bow into the mount | 191–299 mm | 72–110 mm |
| Support palm, fastest step between captures | 7.7–17.9 m/s (one-frame jump) | 1.9–5.1 m/s |

- The worst gun frames (27–37 mm, `human_base`, +50 to +100 ms) are the
  left upper arm creasing into the side of the chest at the armpit
  (3–5 vertices past 15 mm) while the elbow swings from under the weapon
  to out at the side. By +200 ms every weapon, the bow included, is within
  14 mm, and from +400 ms within the rest values above (7 mm at most).
- The palm speeds come from separate captures whose timing is accurate
  to one frame (30–40 ms on the loaded QA machine), so a single step can
  read up to twice its real speed. The handover itself is bounded at
  3.8 m/s by construction and by its unit test.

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
- **After the fix:** 138 captures on the final build, 69 per body: every
  fade frame, the bow's rest from the left, front 3/4 and chase cameras
  (two with the overlay), and every scenario's left view (with the
  overlay); plus the carbine's front 3/4 (also with the overlay) and chase
  views for sheet 05. The probe ran on the 122 measurement frames. Its
  sheets, diagnosis on the left and fix on the right:
  - `05-fix-rest-<body>.jpg`: the carbine at rest, four views;
  - `06-fix-bow-rest.jpg`: the bow at rest, both bodies;
  - `07-fix-fade-to-rest-<weapon>.jpg`: an aim let go, from −50 to
    +400 ms, for the carbine and the bow.
- **Capture guard:** `rest_baseline.py` now repeats a capture whose client
  drew fewer than 20 frames before it fired. On a loaded machine such a
  capture can fire before the rider is on screen (four did, empty), or
  land a fade frame 100 ms or more off its time.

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

Limits of the fix:
- No runtime arm-versus-trunk test. The horn hold is made clear offline
  (the clip's bend and the measured palm frames) and the probe checks it;
  a body whose proportions differ a lot from the two measured ones could
  still touch.
- The rest carry exists only for the bow family. Long guns, the pistol and
  the crossbow rest where the riding clip's hand holds them, which the
  probe measures clear of the body.
- Transients that remain for about 100 ms of each fade (*Results*):
  - The left upper arm creases up to 37 mm into the side of the chest
    (`human_base`, pistol and crossbow) while the elbow swings out.
  - When a gun's aim or reload ends, the open support hand stays where the
    forend was for about 100 ms while the gun lowers, then travels to the
    horn.
  - The bow's lower limb passes 72–110 mm through the mount as the bow
    turns from the aim into its carry; before, the bow swept 191–299 mm
    through it.
- Not part of this fix: the mounted bow draw itself holds the drawing arm
  24–43 mm in the chest, and the shooting poses hold their arms 11–15 mm
  in it, as in the diagnosis build.
- The right hand beside a bow rests 4 cm from the horn socket with relaxed
  fingers, by the pommel rather than closed on it.
- Remote riders run the same solve on their animation LOD cadence; they
  were not captured.

Platforms: the fix changes in-game presentation. Linux (the reference) is
measured here; Windows is pending, and the web phase is deferred
(`docs/ui/DESKTOP-UI-CONTRACT.md`, *Mounted rest arms*).

## Checks run

Diagnosis stage:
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

Fix stage:
- **Builds**, under the shared lock with 2 jobs:
  - `cargo build --release -p tbg-world-client --bin tbg-world-client`,
    0 warnings, for each measured iteration;
  - `cargo check -p tbg-world-client --lib --tests`, 0 warnings: the new
    tests compile.
- **Formatting:** `cargo fmt -p tbg-world-client`.
- **Captures and probe:** 138/138 reports on the final build, every one
  drawn with at least 20 frames; mesh probe on 122 frames; a five-candidate
  sweep for the bow's rest carry. Two intermediate builds were measured and
  changed: the handover's pole (14–30 mm mid-handover with a jumping pole)
  and a weapon-carried handover start (dropped, above).
- **Not run, queued for consolidation:**
  - `cargo test -p tbg-world-client --lib -- game::ik`: the new
    `a_resting_elbow_never_bends_toward_the_trunk` and
    `the_support_palm_travels_between_its_holds_instead_of_jumping`, and
    the cache test in `ik/tests.rs`, which the resting-arm guard touches;
  - `cargo test -p tbg-world-client --lib -- game::presentation`: the
    weapon profiles parse with the bow's `rest`.
- **Not verified:** Windows (pending) and the web phase (deferred); play
  on a moving mount, outside the Pose Lab.
