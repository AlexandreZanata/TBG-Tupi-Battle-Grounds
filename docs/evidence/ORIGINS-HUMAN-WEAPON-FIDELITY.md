# Origins human and weapon fidelity — evidence

Branch `phase/origins-human-weapon-fidelity`, stacked on
`phase/origins-life-justice` (PR #138). Linux is the visual reference;
Windows and desktop web parity are pending (see *Pending checks*).

Contracts: [ART-004 0.2.0](../assets/contracts/ART-004-humanoid-skeleton.md)
(`humanoid_v2` hand), [ART-015](../assets/contracts/ART-015-weapon-presentation.md)
(weapon sockets, joints, presentation profiles, audio markers). How to add a
weapon and validate hand contact:
[WEAPON-PRESENTATION-GUIDE](../assets/WEAPON-PRESENTATION-GUIDE.md).

Gameplay is unchanged: damage, range, cadence, reload time, economy, genetics
and justice rules are not touched. The presentation timeline is the
authoritative action phase; the client keeps no second clock and nothing new
is replicated (no finger or component state goes over the wire).

## What changed

- **Hands.** Every human is rebuilt on `humanoid_v2`: three joints per digit
  (56 bones), named hand poses (`RelaxedHand`, `OpenHand`, `ClosedGrip`,
  `BowGrip`, `BowStringGrip`, `CrossbowSupport`, `LongWeaponSupport`,
  `SidearmGrip`, `ReloadInteraction`, `ObjectPickup`, `SaddleGrip`) shared by
  the Asset Factory clips and the client (`assets/presentation/hands.json`),
  palm sockets on both hands.
- **Weapons.** All seven ranged weapons are rebuilt as articulated assets
  (`arco_explorador` new, `arco_longo_ipe`, `besta_tupi`,
  `pistola_silex_dupla`, `mosquete_cacador_alfa`, `carabina_explorador`,
  `bacamarte_silex`): one material and primitive per LOD, lod0 for first
  person and lod1 for third person with identical joints and sockets, palm,
  sight, projectile and reload sockets, moving bow string and limbs, crossbow
  string and bolt, flint hammer and frizzen, ramrod and pistol barrels. Bows
  attach to the left hand.
- **Presentation.** One declarative profile per weapon key
  (`assets/presentation/weapons.json`, four families plus overrides) drives the
  ready and sight placement, grip poses, palm frames, sling pose, joint
  travels, fire recoil, reload choreography and audio markers. The weapon is
  placed from the aim; the carrying palm is solved onto the weapon's palm
  frame and the weapon follows the palm the arm reached; the support hand
  follows its keys; fingers blend into the poses over the clip.
- **First person.** The same profiles, plus an eye-relative `sight`
  placement. The carrying palm stays inside the frame around the sight line,
  reload and recoil turns are damped to 40 % so a lowered stock never swings
  into the eye, and a view switch glides between the shoulder and eye
  placements with the camera.
- **Humans.** The six humans differ in sex, height, build, age, skin, eye
  and hair colour, hairstyle, facial hair and resting expression; see
  [ORIGINS-HUMAN-DIVERSITY](ORIGINS-HUMAN-DIVERSITY.md).
- **Foley.** Reload steps sound on profile markers once per authoritative
  action (never on reconnection, interest entry, camera switch or LOD
  change); the Explorer's Bow has its own recipe.
- **Tools.** Pose Lab (`--stroke`, `--hand-pose`, camera target, yaw, pitch)
  and the offline hand-contact validator (`tools/assets/previews/hand_contact.py`).

## Captures

All images are framebuffer or Blender Workbench captures of the real assets
(release Linux client, Vulkan, RTX 4060 Laptop, private display). No image is
generated or painted.

| Case | Evidence |
| --- | --- |
| Weapon rebuild, before and after, articulated rest and full travel | [Carbine](media/origins-human-weapon-fidelity/weapon-carabina_explorador.jpg) · [Musket](media/origins-human-weapon-fidelity/weapon-mosquete_cacador_alfa.jpg) · [Blunderbuss](media/origins-human-weapon-fidelity/weapon-bacamarte_silex.jpg) · [Twin pistol](media/origins-human-weapon-fidelity/weapon-pistola_silex_dupla.jpg) · [Crossbow](media/origins-human-weapon-fidelity/weapon-besta_tupi.jpg) · [Explorer's Bow](media/origins-human-weapon-fidelity/weapon-arco_explorador.jpg) · [Ipê warbow](media/origins-human-weapon-fidelity/weapon-arco_longo_ipe.jpg) |
| Hand contact per weapon (back and palm views) | [Crossbow](media/origins-human-weapon-fidelity/hands-besta_tupi.jpg) · [Carbine](media/origins-human-weapon-fidelity/hands-carabina_explorador.jpg) · [Explorer's Bow](media/origins-human-weapon-fidelity/hands-arco_explorador.jpg) · [Twin pistol](media/origins-human-weapon-fidelity/hands-pistola_silex_dupla.jpg) |
| Pose Lab: aim with four weapon families | [Sheet](media/origins-human-weapon-fidelity/pose-aim.jpg) |
| Explorer's Bow pilot at full draw | [Wide and draw-side](media/origins-human-weapon-fidelity/pose-bow.jpg) |
| Reload choreography, every weapon (aim, release, six reload phases) | [Crossbow](media/origins-human-weapon-fidelity/reload-besta_tupi.jpg) · [Carbine](media/origins-human-weapon-fidelity/reload-carabina_explorador.jpg) · [Musket](media/origins-human-weapon-fidelity/reload-mosquete_cacador_alfa.jpg) · [Blunderbuss](media/origins-human-weapon-fidelity/reload-bacamarte_silex.jpg) · [Twin pistol](media/origins-human-weapon-fidelity/reload-pistola_silex_dupla.jpg) · [Explorer's Bow](media/origins-human-weapon-fidelity/reload-arco_explorador.jpg) · [Ipê warbow](media/origins-human-weapon-fidelity/reload-arco_longo_ipe.jpg) |
| Live game, mounted third person: aim, shot, reload against capybaras | [Close crops](media/origins-human-weapon-fidelity/live-mounted.jpg) |
| Live game, first person through a hunt with reloads (every 2 s; empty frames are shots at capybaras the camera is not facing) | [Sheet](media/origins-human-weapon-fidelity/live-first-person.jpg) |

## Hand contact (offline, Blender)

`hand_contact.py` on the published lod0 files and `human_base`
(`humanoid_v2`), ART-015-I02 (nothing deeper than 2 mm):

| weapon | hand | pose | max depth mm (joint) | >2 mm | palm gap mm | I02 |
|---|---|---|---|---|---|---|
| arco_explorador | primary l | BowGrip | 1.88 (index_01_l) | 0 | 8.29 | pass |
| arco_explorador | support r | BowStringGrip | 0.0 | 0 | 75.98 | pass |
| arco_longo_ipe | primary l | BowGrip | 1.73 (thumb_02_l) | 0 | 5.2 | pass |
| arco_longo_ipe | support r | BowStringGrip | 0.84 (ring_02_r) | 0 | 77.9 | pass |
| besta_tupi | primary r | SidearmGrip | 1.98 (pinky_03_r) | 0 | 9.41 | pass |
| besta_tupi | support l | CrossbowSupport | 1.96 (thumb_02_l) | 0 | 3.56 | pass |
| pistola_silex_dupla | primary r | SidearmGrip | 0.99 (thumb_02_r) | 0 | 3.46 | pass |
| pistola_silex_dupla | support l | LongWeaponSupport | 1.27 (thumb_03_l) | 0 | 10.03 | pass |
| mosquete_cacador_alfa | primary r | SidearmGrip | 1.98 (pinky_03_r) | 0 | 9.41 | pass |
| mosquete_cacador_alfa | support l | LongWeaponSupport | 0.0 | 0 | 17.56 | pass |
| carabina_explorador | primary r | SidearmGrip | 1.98 (pinky_03_r) | 0 | 9.41 | pass |
| carabina_explorador | support l | LongWeaponSupport | 0.0 | 0 | 19.05 | pass |
| bacamarte_silex | primary r | SidearmGrip | 1.98 (pinky_03_r) | 0 | 9.41 | pass |
| bacamarte_silex | support l | LongWeaponSupport | 0.0 | 0 | 14.52 | pass |

Before the rebuild every weapon failed: the old palm fallbacks put the
carrying palm on the grip axis, 19–25 mm inside the stock, and the support
thumbs 9–14 mm into the fore-ends. The bow string hand's palm gap is by design
(the string sits in the fingertip creases). The long-gun support palms pass
but float 14–19 mm under the fore-end: `LongWeaponSupport`'s finger loop is
wider than any fore-end (see *Limitations*).

The validator's own self-test (4,000 points against analytic distance, signs
4000/4000) and its posing (matches the client's composition within 0.0006 mm)
were run once. Motion checks of every joint at 0, ¼, ½, ¾ and full travel
found contacts only at rest (pan cover, ramrod channel) and the designed
flint strike.

## Frame cost

Live auto-hunt (`--farm`) at the Hunting Farm, mounted third person,
1920 × 1080, no vsync, release clients on the GPU-presented private display
(RTX 4060 Laptop, Vulkan), 30 s per run with the client's own profiler.
"Base" is `phase/origins-life-justice` (53f96bde) with its own assets; "this
branch" is the final tree. Runs alternate to spread host load; other work was
running on the host (5 to 8 of 16 cores busy).

| Run | Mean FPS | 1 % low FPS | p50 ms | p95 ms | p99 ms | Max ms | Frames over 8.33 ms | Update p50 ms | Texture descriptors MiB |
|---|---|---|---|---|---|---|---|---|---|
| Base 1 | 171.8 | 80.4 | 5.28 | 9.15 | 11.21 | 16.48 | 9.9 % | 3.00 | 655.2 |
| This branch 1 | 204.0 | 96.6 | 4.45 | 7.45 | 9.34 | 14.13 | 2.2 % | 2.47 | 655.4 |
| Base 2 | 233.3 | 114.6 | 3.95 | 6.39 | 7.79 | 13.26 | 0.5 % | 2.23 | 655.2 |
| This branch 2 | 168.9 | 79.8 | 5.68 | 9.13 | 10.80 | 18.47 | 9.5 % | 3.28 | 659.4 |

The two base runs differ by 61 FPS, more than any base-to-branch difference,
so this measurement shows no regression above the host noise and cannot
resolve a smaller one. Neither client holds 120 FPS at the 1 % low in this
hunt, so the 120 FPS goal is **not** shown as met here. First person was not
profiled.

## Tests and checks run

- `cargo test --release --locked -p tbg-world-client --lib -- game::presentation game::ik game::audio game::locomotion game::living game::cues game::mount_profile asset_lab`: 60 passed (before the first-person changes).
- On the final tree: `cargo build --release --locked -p tbg-world-client --bin tbg-world-client` and `cargo test --release --locked -p tbg-world-client --lib -- game::presentation game::ik game::mount_profile game::audio asset_lab`: 37 passed (including the new per-weapon joint override test).
- `cargo fmt -p tbg-world-client -- --check`: clean.
- Asset Factory: `cli.py build` and `cli.py validate` of the seven weapons and six humans (0 findings). On the weapons commit alone and again on the humans commit: `cli.py registry --check` (0 findings), `world_surfaces/bake.py --check` (exit 0) and `python3 -m unittest tests.test_glb tests.test_registry tests.test_recipes` (27 passed).
- Reproducibility: `cli.py build --force besta_tupi human_base` on a clean checkout of the final commit (11 min) rebuilt both LODs of both assets byte-identical to the committed files; only the provenance generator digest moved, as it does for every asset when any generator file changes.
- Live game on a local authoritative fixture: mounted third-person and first-person hunts with `--farm`.

## Limitations

- **Long-gun support hands float 14–19 mm** under the fore-end: the
  `LongWeaponSupport` loop is about 32 mm across. A tighter pose changes
  every weapon clip's baked support hand and needs a character rebuild plus a
  socket refit; it is left for the next pass.
- **Long-gun carrying palms sit 9.4 mm off the wrist** of the stock (heel and
  little finger touch); closer fits push a digit past 2 mm.
- **First person during the auto-hunt.** When `--farm` shoots a target the
  camera is not facing, the body turns to it and the weapon follows the aim
  out of the frame (4 of 12 sampled frames in the final run). The sight-line
  framing applies only while the aim stays inside the view; manual aiming is
  unaffected.
- **First-person wall clipping.** Authoritative obstacles are footprints
  without height, so a pull-back built on them would also retract the weapon
  when aiming over a fence. A height-aware client proxy is needed first.
- **No separate weapon field of view.** It needs an extra render pass; the
  world lens is used and the sight placement is fitted inside it for 4:3 to
  21:9.
- **Bow staves** blend from the riser into the limb joint over a bend zone
  (proposed in ART-015, needs sign-off); a slight bend shows near the fade at
  full draw. The crossbow prod has no limb joints.
- **Surfaces** are procedural; close-up material detail stays below
  hand-painted AAA work. The four shouldered weapons use 2048 maps (44 MiB
  resident each uncompressed, lod0 only for the held weapon).
- **NPC professions** keep their existing living profiles (guard, merchant,
  farmer, explorer) and gain the articulated hands; profession-specific work
  loops are not part of this change.
- **Harness.** `scripts/origins-frontier-tour.py` still speaks wire 1.13, so
  the parked views and the stable-route measurement fail against this
  branch's 1.19 server; captures used the client's own `--farm` mode.

## Pending checks

- Windows and desktop web visual parity of every case above (web phase
  deferred).
- Hand contact on lod1, at full draw and on the `humanoid_v1` fallback.
- A live session with the Explorer's Bow equipped (the fixture account owns
  the crossbow and blunderbuss).
