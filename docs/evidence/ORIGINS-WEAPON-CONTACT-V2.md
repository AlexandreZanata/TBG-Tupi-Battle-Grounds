# Origins weapon contact V2 — evidence

Branch `phase/origins-weapon-contact-v2`, cut from `main` at 29b15c76.
Linux is the visual reference; Windows parity is pending and the web phase is
deferred (see *Pending checks*).

Contract: [ART-015 0.2.0](../assets/contracts/ART-015-weapon-presentation.md)
(**Proposed**: *Contact solver V2*, *Contact Validator V2*, ART-015-I06 and
I07). Authoring and validation:
[WEAPON-PRESENTATION-GUIDE](../assets/WEAPON-PRESENTATION-GUIDE.md). Visual
correspondence:
[contract entry](../ui/DESKTOP-UI-CONTRACT.md#weapon-contact-solver-v2-art-015-020-proposed).

Gameplay is unchanged. Damage, range, cadence, reload ticks, economy,
genetics, justice and every authoritative weapon attribute are not touched,
and the server does no graphics work. The presentation timeline remains the
authoritative action phase. Nothing new is replicated: no bone, finger or
weapon transform goes over the wire.

## Root causes

| Reported defect | Cause found | Fix |
| --- | --- | --- |
| Besta Tupi, first person: the support hand grips the air and both wrists bend impossibly | The fingers closed on their pose whatever the palm had reached. The support target could be out of reach, because the weapon solver kept the forend in reach even when the choreography had moved the hand. The trigger palm's steep wrap needed about 118° of forearm twist at any elbow position. The wrist had no anatomical range. | Contact phases, with the fingers closing only within 2 cm of the contact (`c398553a`). Only the place the support keys hold now is kept in reach (`2133c5a4`). Strain-free stock-wrist and crossbow cradle grips fitted offline (`b0142fa8`). Anatomical wrist and hinge elbow (`c398553a`, `c7e249d5`). |
| Arco Longo de Ipê, third person: an impossible arm | The elbow swivel and the grip roll were chosen from scratch every frame with no wrist limits: nearly equal configurations flipped (the elbow jumped about 7 cm and the wrist rolled 53° between aim and release on the Explorer's Bow), and twist was taken entirely at the wrist. | Wrist limits read in the hand bone's own frame, with the forearm taking half the twist (`c398553a`). Arm memory with hysteresis and a 5 rad/s turn limit (`029e8214`). Bow-handle grip fitted offline (`b0142fa8`). Release keys anchored on the head (`acf33b7c`). |
| Mosquete Caçador Alfa: the stock through the torso | The long-gun reload kept the gun at the shoulder and sent the support hand to a muzzle 1.15 m away, out of any arm's reach. The weapon solver then pulled the gun toward the unreachable hand and into the trunk, and nothing kept the weapon out of the body. | Body and mount clearance capsules (`c4ae0d52`, `c398553a`). The muzzle-loader reload grounds the gun with the butt by the feet so both hands reach the muzzle and ramrod (`acf33b7c`), retimed to the authoritative reload in this pass. |

## What changed

- **Arm and wrist.** Hinge elbow (35° to 97 % of reach), wrist comfortable
  and passive ranges read in the hand's rest frame, half the twist in the
  forearm, up to four hold-and-re-solve passes, strain reported
  (`c398553a`, `c7e249d5`).
- **Continuity.** Arm memory for elbow swivel and grip roll (`029e8214`).
  The shot's kick builds over the first 10 % of the cooldown instead of at
  the shot frame (`14c09d16`). A hand moving between two holds rides an arc
  out from the bore and lets go on the way (`c6095bcf`); a hand that keeps
  its hold (a crossbow string drawn to its latch) slides instead
  (`e0fb139a`).
- **Contact.** Explicit phases (free, approaching, contacting, gripping,
  supporting, releasing, returning); fingers close only on arrival; the
  carrying hand may follow its own keys; `"pose": "grip"` takes each
  weapon's own grip (`c398553a`, `cd317174`).
- **Clearance.** Trunk, head, thigh and mount capsules keep the weapon out
  in bounded steps, with the last valid placement as fallback.
- **Data.** Fitted grips for every weapon. Long-gun loading drill retimed to
  give the lowering and raising swings more of the authoritative reload.
  Validator-measured offset corrections on reload keys. Pistol pouch at the
  front of the belt with the gun held closer. Bows, the crossbow and the
  pistol carry the unmodelled arrow, bolt and cartridge with a relaxed hand
  and close it only on the string, groove or breech (`a2747b1f`,
  `e0fb139a`).
- **Tools.** Pose Lab reports both hands' phases, misses and strain and
  accepts `--aim-pitch`. `contact_sweep.py` and `contact_validator.py`
  measure every frame the game can pose (`5322cfb9`).

## Before and after

Pose Lab sheets, all on `human_base` with the same strokes (aim settled,
0.05 into the shot, the reload at 0.1, 0.25, 0.4, 0.55, 0.7 and 0.9) and the
same cameras. Top row: the base client built from `main` 29b15c76 with its
own presentation data. Bottom row: this branch. The `eye` camera is an orbit
camera parked at the eye and looking ahead, the Pose Lab's stand-in for
first person (the Besta defect was reported in first person). The Pose Lab
has no mount, so mounted poses are shown in the recordings below.

| Weapon | Front | Right side | Left side | Eye (first person) |
| --- | --- | --- | --- | --- |
| `besta_tupi` | [sheet](media/origins-weapon-contact-v2/before-after-besta_tupi-front.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-besta_tupi-right.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-besta_tupi-left.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-besta_tupi-eye.jpg) |
| `arco_longo_ipe` | [sheet](media/origins-weapon-contact-v2/before-after-arco_longo_ipe-front.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-arco_longo_ipe-right.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-arco_longo_ipe-left.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-arco_longo_ipe-eye.jpg) |
| `mosquete_cacador_alfa` | [sheet](media/origins-weapon-contact-v2/before-after-mosquete_cacador_alfa-front.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-mosquete_cacador_alfa-right.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-mosquete_cacador_alfa-left.jpg) | [sheet](media/origins-weapon-contact-v2/before-after-mosquete_cacador_alfa-eye.jpg) |

What they show:

- **Besta, eye.** Before, the support hand's fingers claw upward in the air
  above the stock at aim and at the shot. After, the hand cradles the stock
  under the prod.
- **Ipê, front.** Before, the bow hand and the string hand are bunched
  together in front of the chest with the bow upright against the body.
  After, the bow arm is extended, the string hand anchors under the eye,
  and the reload reaches back past the shoulder and nocks on the string.
- **Musket, front and right side.** Before, the reload raises the gun
  diagonally with the butt sunk in the belly, and the support hand hangs
  open in the air beside the barrel, short of the muzzle. After, the gun
  is grounded with the butt by the feet, both hands reach the muzzle and
  the ramrod, the pan is primed at the hip and the gun comes back up to
  the shoulder.

## Real client recordings

The candidate client on a local fixture server, on the GPU-presented
private display at 1920×1080, in the farm scene with Auto-Farm on. The
clips are cropped around the character. Quarter-speed clips are the same
frames slowed four times (no interpolation). The on-foot take is from
`e0fb139a`; `6d7067b0` later moved the drawing hand up to 2 cm onto the
string, which the sheets above show and which is not visible at this
camera distance. The mounted takes are from the build before `e0fb139a`
(`c6095bcf` with the `a2747b1f` data), whose blunderbuss presentation is
identical: the later commits change only the crossbow and the pistol.

| Clip | Shows |
| --- | --- |
| [foot-3p-besta-shoot-reload.mp4](media/origins-weapon-contact-v2/foot-3p-besta-shoot-reload.mp4) | On foot, third person: Besta Tupi aim, shots and reloads at normal speed |
| [foot-3p-besta-reload-quarter-speed.mp4](media/origins-weapon-contact-v2/foot-3p-besta-reload-quarter-speed.mp4) | One crossbow reload at quarter speed: draw, latch, bolt, back to aim |
| [mounted-3p-blunderbuss-reload.mp4](media/origins-weapon-contact-v2/mounted-3p-blunderbuss-reload.mp4) | Riding the raptor, third person: Bacamarte shots and reloads |
| [mounted-3p-blunderbuss-reload-quarter-speed.mp4](media/origins-weapon-contact-v2/mounted-3p-blunderbuss-reload-quarter-speed.mp4) | The mounted reload at quarter speed |
| [mounted-1p-blunderbuss-reload.mp4](media/origins-weapon-contact-v2/mounted-1p-blunderbuss-reload.mp4) | Riding, first person: the same reload from the eye |
| [mounted-1p-blunderbuss-reload-quarter-speed.mp4](media/origins-weapon-contact-v2/mounted-1p-blunderbuss-reload-quarter-speed.mp4) | The first-person reload at quarter speed |

## Contact Validator V2 results

Every frame the game can pose for `human_base`: aim start and settled, the
quarters, every key, marker and component time, the middle of every key
span and 0.01 after each key and middle, and the kick's build-up (525
frames). Final state of this branch:

| Weapon | Frames | Failing | Hand in weapon, worst | Weapon in body, worst | Closed in the air | Wrist past range | Palm jumps > 4 m/s | Peak palm speed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `mosquete_cacador_alfa` | 106 | 49 | 21 mm | 13 mm | 0 | 0 | 12 | 8.3 m/s |
| `carabina_explorador` | 106 | 39 | 21 mm | 11 mm | 0 | 0 | 33 | 9.8 m/s |
| `bacamarte_silex` | 106 | 53 | 22 mm | 0 mm | 0 | 0 | 28 | 7.2 m/s |
| `pistola_silex_dupla` | 56 | 13 | 10 mm | 0 mm | 1 | 0 | 9 | 8.6 m/s |
| `besta_tupi` | 53 | 13 | 14 mm | 7 mm | 2 | 0 | 5 | 6.8 m/s |
| `arco_longo_ipe` | 49 | 1 | 2 mm | 0 mm | 0 | 0 | 2 | 5.1 m/s |
| `arco_explorador` | 49 | 0 | 2 mm | 0 mm | 0 | 0 | 2 | 4.8 m/s |
| **All** | **525** | **168** | | | **3** | **0** | **91** | |

Across the iterations of this pass, on the same 525 frames: failing frames
201 after the retime and the key corrections, 175 with the transfer arc,
167 with the sliding draw and the relaxed carries, and 168 once the
crossbow's draw hand follows the string itself (before that, the hand ran
up to 2 cm ahead of the linearly travelling string and counted as touching
because its fingers lay on the stock; now the string's apex is in the
fingers, with one frame 3.2 mm off). No wrist is past its
range on any frame. All settled aims and every key time pass on the bows.
The first sweep of the branch (keys and quarters only, 325 frames) measured
long-gun palm peaks of 16 to 24 m/s; the retimed drill peaks at 7 to
10 m/s.

The base client cannot be measured the same way: its Pose Lab does not
export node transforms (`motion.pose` is added by this branch), so the
"before" state is shown by the sheets above and not by numbers.

**Other playable bodies** (`--quarters`: aim and the quarters, 84 frames
each, before the sliding draw):

| Body | Failing | What fails |
| --- | ---: | --- |
| `frontier_soldier` | 45 of 84 | Every bow and pistol frame: the primary fingers sink 2.2–2.3 mm into the grip (limit 2 mm). Bow wrists 0.20–0.22 rad past range at the start of the aim. A few reload frames 3–13 mm. |
| `relic_scout` | 59 of 84 | Long guns and crossbow: the primary fingers sink 2.1 mm into the grip on nearly every frame. Reload frames up to 20 mm. Musket wrist 0.31 rad past range at mid-reload. |

The grips were fitted on `human_base`; the other bodies' hands are a little
larger, so the same finger curl sinks just past the 2 mm limit.

## Remaining limitations

- **Interpolated paths still penetrate.** Between keys the long guns'
  carrying hand passes 16–22 mm into the stock while it moves from the grip
  to the pan, hammer or ramrod and back. The support hand passes 10–13 mm
  while it slides along the barrel. The pistol's support passes up to
  10 mm and the crossbow's up to 14 mm (bolt into the groove, back to the
  cradle). Key frames themselves pass.
- **Long-gun hand speed.** The authoritative reloads (musket 1.5 s,
  blunderbuss 1.2 s, carbine 1.0 s) leave about 2.5 m of weapon travel for
  a full muzzle-loading drill, so palms peak at 7–10 m/s against the 4 m/s
  target of ART-015-I07. Meeting it needs a shorter drill or longer reload
  times; the times are authoritative and were not changed.
- **No hand-held props.** Arrows, bolts, cartridges, powder and balls are
  not modelled in the hand, so the hand fetching them travels relaxed.
- **Other bodies** sink 0.1–0.3 mm past the limit on grips fitted to
  `human_base` (table above). Per-body grip fitting is not done.
- **First person.** The muzzle-loading reload brings the muzzle and the
  pouring hand to within a few centimetres of the eye, so for a fraction of
  a second a hand fills a corner of the screen. The first-person view is
  the same model as the third-person one, by design.
- **Mount.** Weapon-versus-mount clearance (the raptor's torso capsule) is
  checked in the live recordings only; the Pose Lab has no mount, so there
  is no numeric mounted sweep.
- **Earlier open items, unchanged.** The trigger finger does not reach the
  trigger on the long guns; the stock-wrist palm keeps a ~10 mm gap; the
  Ipê string hand misses the string by ~2 cm at a 0.35 rad aim pitch; the
  blunderbuss is lowered, not grounded.

## Remote players, audio and performance

- **Remote players** run the same presentation and IK as the local player,
  from the replicated action phase. Nothing new is replicated.
- **Audio.** Reload sounds fire once per profile marker the weapon phase
  crosses, per entity (`locomotion/cues.rs`). The camera mode and the LOD
  do not take part. A reconnection or resumed timeline (a jump over 0.35
  or a discontinuity) sounds nothing rather than repeating. Markers moved
  with the retimed keys, so sounds stay on the motion.
- **Performance.** One pass each of the Mount Stable route (riding, so the
  rider's IK and weapon clearance run every frame) at 1920×1080 on the
  GPU-presented private display, with 4.1–4.5 of 16 host cores busy:

  | Client | Mean FPS | Frame p50 / p95 / p99 | Main-world update p50 / p95 | GPU passes |
  | --- | ---: | --- | --- | ---: |
  | Base (`main` 29b15c76) | 134.7 | 7.27 / 8.58 / 10.21 ms | 3.08 / 4.42 ms | 3.07 ms |
  | This branch | 135.6 | 7.25 / 8.38 / 9.71 ms | 2.99 / 4.12 ms | 3.12 ms |

  No measurable change: the differences are within one pass's noise. The
  scene has one rider; a crowd of armed players was not measured.

## Tests run

- `cargo test --locked -p tbg-world-client --lib -- game::ik game::presentation game::audio game::locomotion::cues`:
  46 passed, on the branch merged with `main` 6397d808 (and again after
  `6d7067b0`).
- Contact Validator V2 sweeps as above; commands in the
  [guide](../assets/WEAPON-PRESENTATION-GUIDE.md#validating-the-posed-frames-contact-validator-v2).

## Pending checks

- **Windows**: visual parity of the contract entry rows is pending (no
  Windows capture in this pass).
- **Desktop web**: deferred by the owner's desktop milestone (2026-12-03).
- **Full suite**: not run (owner policy: only on explicit request).
- **Outside this change.** In 4 of 9 recording takes the server closed the
  session with *Connection rate limited* during Auto-Farm combat, with
  both candidate builds. This branch changes no input, Auto-Farm or
  protocol code. Those takes were discarded and re-recorded;
  the cause is not investigated here.
