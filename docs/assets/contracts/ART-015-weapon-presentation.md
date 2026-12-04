# ART-015 — Weapon presentation, hand contact and articulated weapons

**ID** — `ART-015`

**Version** — 0.1.0 (**Proposed**, HUMAN/WEAPON/MOTION fidelity pass, 2026-12-04)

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

## Implementation paths

Generators in `tools/assets/generators/equipment/`, hand rig in
`tools/assets/generators/humanoid/`, profiles in
`crates/tbg-world-client/src/game/presentation/`, contact validation in
`tools/assets/previews/hand_contact.py`, evidence in
`docs/evidence/ORIGINS-HUMAN-WEAPON-FIDELITY.md`.
