# Weapon presentation guide: adding a weapon and validating hand contact

How to make a ranged weapon look held, aimed, fired and reloaded by real hands,
in first and third person, without writing per-weapon code. The rules are in
[ART-015](contracts/ART-015-weapon-presentation.md) (weapon sockets, joints,
profiles, audio markers) and [ART-004 0.2.0](contracts/ART-004-humanoid-skeleton.md)
(`humanoid_v2` hand). Gameplay values (damage, range, cadence, reload time)
are authoritative and never change here.

## Adding a weapon

1. **Catalog.** The weapon exists in the authoritative catalog with a stable
   key (for example `arco-explorador`) and an ordinal the server sends. The
   client's `WEAPONS` table (`crates/tbg-world-client/src/game/mount_profile.rs`)
   maps the ordinal to the key, the asset id, icons and projectile visuals.
2. **Asset.** Author the generator under `tools/assets/generators/equipment/`
   and its recipe under `asset_source/equipment/`:
   - asset origin at the carrying palm;
   - `socket_hand_primary`, `socket_hand_support` in the palm frame
     (origin at the palm skin centre, +Y out of the palm, +Z along the
     extended middle finger), `socket_sight`, `socket_projectile_origin`,
     the reload sockets that apply and the legacy grip sockets;
   - articulated joints from the ART-015 table, resting in the ready state,
     rigid parts skinned 100 % to their joint;
   - `attach.rigs` lists `humanoid_v1` and `humanoid_v2`; bows attach to
     `weapon_left`, everything else to `weapon_right`.
   Build with `python3 tools/assets/cli.py build <id>`, validate with
   `cli.py validate <id>`, rebake the mip tails
   (`python3 tools/assets/world_surfaces/bake.py` — it needs numpy, so no `-S` — then `--check`).
3. **Profile.** Add the key to `assets/presentation/weapons.json`: pick the
   family (`long`, `sidearm`, `crossbow`, `bow`) and override only what
   differs (sling pose, recoil, third-person posing, reload start cue). A
   genuinely new way of holding a weapon is a new family: grip poses from
   the pose library, palm fallbacks, joint travels, the `fire` and `reload`
   timelines and markers. Times are fractions of the authoritative action;
   every reload ends at the ready pose with every component back at 0.
   Every weapon has its own `rest`: how it is carried while not used,
   `standing` (on foot) and `mounted` (seated), each mode
   `{"support", "idle", "walk"?, "run"?, "sway"?}`. A carry is
   `{"at": "pelvis" | "<body socket>", "offset": [...], "direction": [...],
   "roll": degrees}`: the primary palm goes to `offset` in that frame
   (`pelvis`: the pelvis joint turned with the chest, +X the body's left,
   +Y up the spine, +Z forward, the same seated and standing), with the
   bore (+Z) turned onto `direction` and rolled about it, as `stow` turns
   it on the back. `walk` and `run` blend in with the gait (each falls back
   to the slower one); `sway` sets the carrying hand's breath lift and its
   stride sway (meters, at most 0.02 and 0.04). `support` places the other
   hand: `horn` (seated only, the default there), `weapon` (both hands on
   the weapon's grips) or `free` (left to the clip; the default standing).
   The arm reaches the carry with the aim's grip and the arm clearance
   guard; the weapon is pushed out of the body, the legs and the mount when
   it would cut them, and eases out of the carry as an aim starts. Shape a
   carry by the weapon's size, weight and grips (bows lowered at the side,
   the crossbow and long guns in both hands at a low port on foot, the
   muzzle a little raised so the stock drops under the carrying forearm,
   upright on the thigh seated); a weapon overrides its
   family's carry only where it differs. Check it with `rest_poses.py`,
   then `rest_clearance.py`.
4. **Sound.** Add the weapon's recipe under `tools/audio/recipes/weapons/`
   with the events its markers name (`contact`, `draw`, `nock`, `latch`,
   `ramrod`, `prime`, `cock`, `close`, `mech`) plus `shot`, `impact`,
   `reload`, `equip`. A missing event is silent.
5. **Check.** `cargo test -p tbg-world-client --lib -- game::presentation`
   (profiles parse, every catalog weapon has one, every choreography returns
   to ready, every weapon rests its own way seated and standing), then
   the Pose Lab and contact checks below.

## Pose Lab (in-engine)

The Asset Lab freezes any stroke of any weapon on any human and frames it
closely. Example, the Explorer's Bow at the middle of its reload, seen from the
archer's right:

```bash
tbg-world-client --asset-lab --asset-root assets --asset human_base \
  --attach weapon_left=arco_explorador --profile-grip --stroke reload:0.5 \
  --camera-target 0.0,1.35,0.25 --camera-distance 1.1 --camera-yaw -1.2 \
  --camera-pitch 0.15 --no-panel --capture out.png
```

- `--stroke aim:SECONDS | release:T | reload:T` holds the weapon in that
  phase; `--hand-pose NAME` holds both hands in a named pose without a weapon.
- `--camera-target X,Y,Z`, `--camera-yaw`, `--camera-pitch` (radians) and
  `--camera-distance` frame hands and grips.
- The report written by `--report` includes the measured solver cost.
- `--mount ID` seats the subject on that mount with its fitted saddle, as
  play seats the local rider: the support hand rests on the saddle horn, and
  moves to the forend while a `--stroke` runs. `--offhand none` leaves the
  support hand to the clip. `--rest-after SECONDS` lets go of the stroke, so
  the rider fades to rest as after a shot. `--volumes` draws the clearance
  capsules, the mount's torso capsule, the saddle horn and the support goal
  through the model. `tools/assets/previews/rest_baseline.py` captures the
  seated rest of every weapon family, and `rest_clearance.py` (Blender)
  measures how deep each arm and the weapon sit in the body
  ([rider rest diagnosis](../evidence/ORIGINS-RIDER-REST-DIAGNOSIS.md)).

## Validating hand contact (offline, Blender)

`tools/assets/previews/hand_contact.py` poses the human hand with the
profile's grip, places the weapon on the palm frame and measures the
interpenetration of the skinned hand against the weapon mesh (ART-015-I02:
nothing deeper than 2 mm), contact coverage of the finger and palm pads, and
suggests socket and flexion corrections. Run it after changing a weapon's
sockets or geometry, a grip pose, or the hand; its usage is in the script's
docstring. The runtime never tests triangles: the grips are made correct
offline and the client reproduces them exactly.

## Authoring hand keys (Contact Solver V2)

- End every stroke with the hands on their grips using `"pose": "grip"`:
  it takes the pose that hand holds this weapon with, so a weapon that
  overrides its grip pose never snaps from the family's pose.
- Give every `body.<socket>` key a palm frame (`normal`, `fingers`). A body
  key without one keeps its neighbour's rotation: a support palm turned up
  under the forend, carried to a pouch, strains the wrist.
- A weapon's fire grip (`grip.fire`, used for the first 0.12 of the shot)
  must be fitted like its carrying grip; a bow whose fire grip differs from
  its handle grip sinks into the riser on every release.
- A hand moving between two places with a hold at either end rides a short
  arc off the surface and opens its fingers on the way (ART-015 transfers).
  A hand that keeps its hold on the way (a crossbow string drawn back to
  its latch) marks its destination key `"slide": true`: no arc, no let-go.
  A hand that pulls a moving part anchors its keys where that part ends
  and `follow`s its joint, so it rides the part's own travel instead of an
  eased path that runs ahead of it.
  A hand that carries something the model does not show (an arrow, a bolt,
  a cartridge) should travel with `"contact": false` and a relaxed pose,
  including at the pouch or quiver it reaches into: a pinch in the air
  reads as gripping nothing.
- The reload is time-scaled to the authoritative reload (0.6 to 1.5 s), so
  distance is speed. Every key span stops at its keys (eased), so a swing
  peaks at 1.5 times its average speed. Give big swings (a long gun lowered
  to the feet and raised again) their own long spans, and time the keys of
  a hand that holds the weapon with the weapon's own keys.
- Shorter weapons in a family usually need their own reload `weapon` keys:
  the same offsets stand a short gun lower and strain both wrists.

## Validating the posed frames (Contact Validator V2)

The static check above proves a grip; the sweep proves what the game shows
on every frame it can freeze:

```bash
WGPU_BACKEND=vulkan python3 tools/assets/previews/contact_sweep.py \
  --client target/release/tbg-world-client --out /tmp/contact --jobs 4
blender -b --factory-startup -t 2 \
  --python tools/assets/previews/contact_validator.py -- /tmp/contact \
  --json /tmp/contact.json --table /tmp/contact.md
```

The sweep runs the working tree's presentation files (it sets
`TBG_PRESENTATION_DIR`), so a data change needs no rebuild. `--weapon ID`
narrows it, `--aim-pitch R` aims up or down, `--character ID` poses another
human and `--quarters` keeps only the aim and the quarter strokes (a quick
pass). The validator's `--suggest` prints the offset change that clears a
hand too deep at one of its keys. The validator's table lists
every hand on every frame with its phase, contact, miss, strain, depth and
nearest distance per digit, then the palm steps across keys and stroke
boundaries. The rules are in the script's docstring and ART-015-I06/I07.
