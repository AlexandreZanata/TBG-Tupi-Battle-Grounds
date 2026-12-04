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
   (`python3 -S tools/assets/world_surfaces/bake.py`, then `--check`).
3. **Profile.** Add the key to `assets/presentation/weapons.json`: pick the
   family (`long`, `sidearm`, `crossbow`, `bow`) and override only what
   differs (sling pose, recoil, third-person posing, reload start cue). A
   genuinely new way of holding a weapon is a new family: grip poses from
   the pose library, palm fallbacks, joint travels, the `fire` and `reload`
   timelines and markers. Times are fractions of the authoritative action;
   every reload ends at the ready pose with every component back at 0.
4. **Sound.** Add the weapon's recipe under `tools/audio/recipes/weapons/`
   with the events its markers name (`contact`, `draw`, `nock`, `latch`,
   `ramrod`, `prime`, `cock`, `close`, `mech`) plus `shot`, `impact`,
   `reload`, `equip`. A missing event is silent.
5. **Check.** `cargo test -p tbg-world-client --lib -- game::presentation`
   (profiles parse, every catalog weapon has one, every choreography returns
   to ready), then the Pose Lab and contact checks below.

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

## Validating hand contact (offline, Blender)

`tools/assets/previews/hand_contact.py` poses the human hand with the
profile's grip, places the weapon on the palm frame and measures the
interpenetration of the skinned hand against the weapon mesh (ART-015-I02:
nothing deeper than 2 mm), contact coverage of the finger and palm pads, and
suggests socket and flexion corrections. Run it after changing a weapon's
sockets or geometry, a grip pose, or the hand; its usage is in the script's
docstring. The runtime never tests triangles: the grips are made correct
offline and the client reproduces them exactly.
