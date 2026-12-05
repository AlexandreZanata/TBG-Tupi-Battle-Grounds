# ART-015 — Weapon presentation, hand contact and articulated weapons

**ID** — `ART-015`

**Version** — 0.2.0 (**Proposed**, Weapon Contact Solver V2, 2026-12-04; 0.1.0 HUMAN/WEAPON/MOTION fidelity pass)

**Status** — Proposed. Defines what a ranged weapon asset exports so the client
can hold, aim, fire and reload it with hands that touch the right surfaces,
in first and third person, without per-weapon code.

**Owner** — Origins asset pipeline and client presentation maintainers.

**Consumers** — Equipment generators (`tools/assets/generators/equipment/`),
the humanoid hand rig (ART-004 `humanoid_v2`), the client presentation
profiles (`crates/tbg-world-client/src/game/presentation/`), the IK chain
(`game/ik/`), the Audio Factory weapon recipes.

## Objective and scope

A weapon is presented by data: its GLB (geometry, sockets, articulated
components) and one presentation profile (grip poses, stroke, recoil,
reload choreography, audio markers). Adding a weapon means producing those
two things; the client code does not branch on a weapon's ordinal.

Gameplay is out of scope. Damage, range, cadence, reload time, wear and
ownership stay authoritative (C011, ECO04). The presentation timeline only
maps the authoritative action phase to motion (ART-006-I01).

## Frames

All frames below are in glTF/Bevy space of the weapon asset: **+Y up, +Z
toward the muzzle (the asset front), +X the weapon's left**. Blender authoring
space is +Z up, front −Y, left +X; the exporter converts (x, y, z) → (x, z, −y).

### Palm frame

Every hand socket, on a weapon or on a character, uses one **palm frame**:

| Axis | Meaning |
| --- | --- |
| origin | centre of the palm skin, midway between the thenar and hypothenar pads |
| +Y | out of the palm (the palmar normal, away from the palm surface) |
| +Z | along the extended middle finger, wrist toward fingertip |
| +X | `Y × Z` (right hand: toward the little finger; left hand: toward the thumb) |

A character exports `socket_palm_l` and `socket_palm_r` in this frame
(`humanoid_v2`, ART-004). A weapon exports the frame the palm must take to
hold it. The client rotates the wrist so the two frames coincide, then poses
the fingers from the profile's grip pose.

## Sockets

Empty nodes, unit scale, parented to `asset_root` unless stated
(ART-007-I03). Rotations are meaningful only for the palm sockets and
`socket_sight`.

| Socket | Weapons | Meaning |
| --- | --- | --- |
| `socket_hand_primary` | all | Palm frame of the hand that carries the weapon: trigger hand on guns and the crossbow, bow hand on the riser of bows. |
| `socket_hand_support` | all | Palm frame of the second hand at rest: forend of guns and the crossbow; on bows the string hand hooked on the nock, parented to `bow_string`. |
| `socket_grip_right`, `socket_grip_left` | all | Kept for ART-007 compatibility: positions of the right and left palms, identity rotation. |
| `socket_projectile_origin` | all | Visual muzzle or nock exit of the projectile (unchanged). |
| `socket_sight` | all | The point the eye aligns behind in first person; +Z is the line of sight. |
| `socket_reload_muzzle` | muzzle-loaders | Mouth of the bore, where the support hand pours and the ramrod enters. |
| `socket_reload_pan` | flintlocks | Priming pan, where the support thumb and index prime. |
| `socket_reload_ramrod` | long flintlocks | Head of the stowed ramrod, where the support fingers pinch to draw it. |
| `socket_reload_hammer` | flintlocks | Top of the cocked hammer, where the primary thumb pulls it back. |
| `socket_reload_breech` | twin pistol | Hinge of the barrel cluster, where the support hand tips it open. |
| `socket_reload_string` | crossbow | The string's released position at the front of the stock. |
| `socket_reload_latch` | crossbow | The latch the string is drawn to. |
| `socket_reload_groove` | crossbow | Rear of the bolt groove, where the bolt is laid. |
| `socket_arrow_rest` | bows | Arrow shelf on the riser, where the shaft rests. |

## Articulated components

A weapon with moving parts exports a small armature. Component vertices are
skinned rigidly to their joint; only a string blends (straight segments from
each limb tip to the nock). **Proposed** (ART-015 weapon rebuild): a bow stave also blends, from 100 %
`weapon_root` at its limb pivot to 100 % limb joint over a bend zone
(0.27 m on the Explorer's Bow, 0.30 m on the warbow), so the limb bends
instead of hinging at the fade; parts carried on a limb (tips, bindings)
stay rigid. Joint rest poses are the **ready-to-fire** state
the weapon is seen in most. The client drives joint local transforms; no clip
is required.

| Joint | Weapons | Rest (ready) | Client motion |
| --- | --- | --- | --- |
| `weapon_root` | all articulated | asset origin, identity | never moved |
| `bow_string` | bows | string at brace height, nock point | translate −Z (toward the archer) by the draw |
| `bow_limb_upper`, `bow_limb_lower` | bows | limbs at brace | rotate toward the archer about their riser end, proportional to draw |
| `bow_arrow` | bows | arrow nocked on `bow_string`, pointing +Z | follows the string while drawn; hidden after release; carried by the string hand during the reload |
| `crossbow_string` | crossbow | string latched (cocked) | jumps forward on release, is drawn back to the latch during reload |
| `crossbow_bolt` | crossbow | bolt in the groove | hidden after release; laid into the groove during reload |
| `flint_hammer` | flintlocks | cocked | rotates forward on fire, is thumbed back during reload |
| `flint_frizzen` | flintlocks | closed over the pan | snaps open on fire, is closed after priming |
| `ramrod` | blunderbuss, carbine, musket | stowed under the barrel | slides out along +Z, enters `socket_reload_muzzle`, returns |
| `pistol_barrels` | twin pistol | closed | tips down about `socket_reload_breech` to load, snaps closed |

The client moves a joint about an axis, or along a vector, given **in the weapon
asset frame** through the joint's own origin, whatever the bone's roll: the
pivot matters, the bone orientation does not. Each profile states the full
travel (`rotate` + `degrees`, `translate` in meters, or `hide`); the timeline
gives a value from 0 (rest, ready) to 1 (full travel). A hidden part is
collapsed with a zero joint scale, so it must be skinned 100 % to its joint.
`bow_arrow` is parented to `bow_string`; `socket_hand_support` of a bow and
`socket_reload_ramrod` follow their moving joint by parenting.

A component that cannot move without a visible gap is modelled with the
gap closed at rest and an inner surface that stays hidden through its motion
range (bores, pan, latch).

## Geometry, materials and LODs (Proposed budget)

| LOD | Use | Triangles | Textures (color / normal / ORM) |
| --- | --- | ---: | --- |
| `lod0` | local first person and near third person (≤ 8 m) | ≤ 6,000 | 1,024 / 1,024 / 512 default; 2,048 color and normal only where the first-person texel density needs it |
| `lod1` | remote and far | ≤ 800 | 512 / 256 / 128 |

One material, one primitive per LOD (ART-008). Both LODs carry the same
sockets and joints (ART-007-I05). Metallic is non-zero only in metal and
brass regions; wood, leather, fiber, bone and feather keep metallic 0 with
their own roughness. Wood shows its grain along the part's long axis. Edges
that face the camera in first person carry a small bevel.

## Presentation profiles

`assets/presentation/weapons.json` holds one profile per weapon stable key
(the catalog and audio key, such as `arco-explorador`). A weapon names a
family (`long`, `sidearm`, `crossbow`, `bow`) and may override a few values;
the family carries:

- the carrying hand (`primary_hand`) and whether its arms are socket-driven
  in third person (`third_person_pose`; first person always is);
- the ready palm offset from the carrying shoulder (`ready`) and from the eye
  in first person (`sight`), the cant (`roll`) and both elbow poles, all in
  the aim basis (+Z along the aim, +Y up, +X the shooter's left);
- the hand poses (`grip`: carrying hand, trigger squeeze, support hand) from
  the `humanoid_v2` pose library (`assets/presentation/hands.json`);
- palm frames to use while a weapon file has no palm sockets (`palms`, as a
  palmar normal and a finger direction in the asset frame);
- the sling pose when stowed, the joint travels (`joints`), the aim settle
  and draw (`aim`);
- the `fire` and `reload` timelines: weapon excursion keys (`offset`, `turn`
  as muzzle up / muzzle left / roll), support-hand keys (`at` a weapon socket
  key or `body.<socket>` of the holder, an asset-frame `offset`, a `pose`),
  component knots and audio markers.

Order of solution each frame (`game/ik`, `game/presentation`): components
from the stroke → weapon transform from aim, ready and excursion → carrying
hand: wrist target = palm target − hand rotation · body palm offset, two-bone
arm, hand rotation onto the palm frame → the weapon follows the palm the arm
reached → support hand to its key (same palm rule) → finger poses blended
over the clip. Remote and far bodies use the same data; finger posing stops
at the far animation LOD.

### Contact solver V2

The chain above keeps the hands on the weapon with an anatomical arm and an
explicit contact model. Priorities, highest first: anatomy, contact, no
penetration, continuity, framing. A pose that cannot satisfy them all gives
up the lower ones: the palm misses rather than the wrist breaking, and a
frame the clearance cannot solve shows the last valid placement.

- **Arm.** The elbow is a hinge that never closes past 35° nor locks
  straight (a target asks at most 97 % of the arm's length). Each wrist has
  a comfortable range (flexion 65°, extension 60°, radial 18°, ulnar 32°,
  twist 85°) that steers the choice and a passive range (80°/70°/20°/38°/90°)
  it is finally held in, read in the hand bone's own rest frame. The forearm
  takes half of the wrist's twist about its own long axis. A palm the wrist
  cannot reach is held at the limit and the arm re-solves so the palm
  arrives (up to four passes); a wrist still outside its range is held and
  the palm misses.
- **Elbow and roll choice.** The elbow swivel about the shoulder-to-wrist
  line and the roll round the grip (`palms.<role>.grip`) come from a small
  deterministic grid scored by wrist discomfort. Each arm remembers its last
  choice: candidates pay a hysteresis cost per radian away from it, and the
  held choice turns toward the frame's best at most 5 rad/s, so a change of
  configuration swings the elbow over a few frames instead of snapping it.
  The memory resets when the posed weapon changes.
- **Hand keys.** A key's `at` is a weapon socket, the hand's own grip, or
  `body.<socket>`; it carries a full palm frame (`normal`, `fingers`) in
  that reference's frame, a `pose` (`grip` takes the pose that hand holds
  this weapon with), whether the hand holds there (`contact`), the joint
  travel it rides (`follow`) and whether the hand keeps its hold on the way
  there from the previous key (`slide`). A body key without a frame keeps the rotation
  of its neighbour key, so a body key between weapon keys needs its own
  frame.
- **Contact phases.** Between two keys a hand is `free`, `approaching`,
  `contacting`, `gripping`, `supporting`, `releasing` or `returning`. Only a
  palm within 2 cm of its contact holds; a contact whose palm has not
  arrived opens toward the relaxed hand between 15 and 45 mm of miss, so
  fingers close only on contact.
- **Carrying hand.** A weapon key may release the carrying hand (to reach a
  pouch, the ramrod or the pan); the weapon stays where it settled and the
  hand follows its own keys.
- **Transfers.** A hand moving between two places with a hold on the weapon
  at either end rides an arc out from the bore in between: 15 % of the
  distance, at most 3 cm, at the middle of the move, and none at either
  end. Out from the bore rather than along the palm normal, because a
  normal slerped between two holds can face the weapon. A `slide` key (a
  string drawn to its latch) has no arc: the hand keeps its hold. The arc counts as a miss, so the fingers let go on the
  way and close again where the hand arrives.
- **Shot.** The kick builds over the first 10 % of the shot stroke (a few
  frames) and recovers by the end of the authoritative cooldown, so no hand
  jumps at the shot.
- **Body clearance.** Capsules of the trunk, head and thighs (and the
  mount) push the weapon out in at most four bounded steps; a placement
  deeper than 8 mm is invalid and the last valid one is shown.

### Contact Validator V2

`tools/assets/previews/contact_sweep.py` freezes each weapon in the Pose Lab
at the start of its aim and settled in it (`aim:0`, `aim:2`), and at 0, 25,
50, 75 and 100 % of its fire and reload strokes plus every key, marker and
component time, the middle of every key span (where eased motion is
fastest), the kick's build-up, and 0.01 after each key and middle.
`tools/assets/previews/contact_validator.py` skins the character's hands
and the weapon from each report's node transforms and measures every hand
vertex against the weapon. A frame fails on a hand deeper than 2 mm, a hand
closed in the air (its keys ask for contact, its fingers are closed and
nothing is within 3 mm), a holding palm more than 2 cm off its contact, a
wrist strained past 0.2 rad, or the weapon more than 8 mm inside the body.
Across samples it fails a palm faster than 4 m/s between two samples at
most 0.011 of a stroke apart (timed with the weapon's authoritative release
and reload seconds from `content/`), and a palm jumping more than 2 cm
across a stroke boundary: the settled aim to the shot, the end of the shot
to the reload, and the end of the reload to the start of the next aim.
`--suggest` prints, for a hand too deep at one of its own keys, the
smallest offset change that clears it while a digit still touches.

## Audio markers

Each presentation profile places markers on the normalized reload and fire
timelines. A marker emits the weapon's Audio Factory event of the same name
once per authoritative action sequence (never again on reconnection, AOI
entry, camera switch or LOD change):

`reload` (start), `contact`, `draw`, `nock`, `latch`, `ramrod`, `prime`,
`cock`, `close`, `mech`, `ready`.

A missing event is silent and never substitutes another weapon's sound.
A marker crossed by a forward phase step sounds once; a step larger than 0.35
of the timeline (a reconnection or a resumed action) and a presentation
discontinuity sound nothing. The composite `reload` cue at the start of the
action plays only where the profile sets `voice_reload_start`; elsewhere the
step markers carry the sequence and the composite would repeat it.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-015-I01` | Every ranged weapon exports `socket_hand_primary`, `socket_hand_support`, `socket_projectile_origin` and `socket_sight` in every LOD. |
| `ART-015-I02` | A palm socket's frame is the palm frame above; a hand posed to it with the profile's grip pose leaves no finger or palm vertex deeper than 2 mm inside the weapon mesh (measured offline, `tools/assets/previews/hand_contact.py`). |
| `ART-015-I03` | Articulated joints carry the names above and rest in the ready state; the client moves them, never the clip. |
| `ART-015-I04` | Presentation never creates, consumes or duplicates an item, projectile or sound beyond the authoritative action (ART-007-I08). |
| `ART-015-I05` | The reload timeline is the authoritative reload phase; a choreography longer or shorter than the authoritative reload is time-scaled, never the reverse. |
| `ART-015-I06` (**Proposed**) | On every frame the Pose Lab can freeze, each hand passes Contact Validator V2: no vertex deeper than 2 mm in the weapon, no closed hand in the air, no holding palm more than 2 cm off its contact, no wrist past its passive range by more than 0.2 rad, and the weapon no deeper than 8 mm in the body. |
| `ART-015-I07` (**Proposed**) | No palm moves faster than 4 m/s within a stroke or jumps more than 2 cm across a stroke boundary (aim, shot, reload, aim), and no elbow changes configuration within one frame. |

## Implementation paths

Generators in `tools/assets/generators/equipment/`, hand rig in
`tools/assets/generators/humanoid/`, profiles in
`crates/tbg-world-client/src/game/presentation/`, contact validation in
`tools/assets/previews/hand_contact.py` (static grips) and
`tools/assets/previews/contact_sweep.py` with `contact_validator.py` (the
frames the game poses), evidence in
`docs/evidence/ORIGINS-HUMAN-WEAPON-FIDELITY.md` and
`docs/evidence/ORIGINS-WEAPON-CONTACT-V2.md`.
