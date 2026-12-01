# SR13 — The toxodon, the mini-boss forms and the raptor's low bite

Branch `phase/origins-beta`, 2026-12-01. Host: Linux, Blender 4.5.17 LTS
(factory builds on 2 CPU threads; evidence renders on the RTX 4060 with
OptiX). Renders and gait reports are not committed (binary evidence,
ART-012). Validation level: work front, per [VALIDATION](../../VALIDATION.md).

## Shared quadruped blocks

`tools/assets/generators/quadruped/` now holds what the capybara and the
toxodon share: `body.py` (runtime mesh, rigid shells, bake cage, UV
regions), `motion.py` (planted-foot leg solve, gait foot tracks, the 30 Hz
bake with optional per-clip key sets) and `shading.py` (sparse scars). The
capybara moved onto them unchanged: its rebuild is byte-identical
(`db31023c…b562`). Elder options are inert at their defaults
(`ear_notch` 0, `grizzle` 0.32, `scar` 0).

## Toxodon (`ungulate_toxodon_v1`, rig `ungulate_quadruped_v1`)

Toxodon platensis for a semi-realistic MMORPG read, no horns: a massive
barrel body under a withers hump, a deep chest, short columnar legs on
three blunt hoof-like toes joined by a pad, a big head carried low with a
very broad, deep, blunt muzzle and wide nostrils, small eyes under heavy
brows, small rounded ears and a short thin tail with a dark tuft. Hide:
grey-brown with large darker blotches on the back fading down the flanks,
a lighter belly, a thick-skin crackle, short sparse hair streaks and fold
creases around the neck and the leg joints, all baked into color, normal
and roughness. Authored at half size so the shared sculpt voxel and skin
constants keep the scale they were tuned at; the build scales to the recipe
length (snout to tail).

The ancestral mini-boss (`toxodon_ancestral`) is a recipe variant: the
same sculpt, rig, triangle budget and clips at 1.3x length (UV seam splits,
and so the exported vertex count, differ slightly because the mesh is
unwrapped after scaling: 3,822 vs 3,798 vertices), dark slate-umber hide,
stronger folds and mottling, and a few long pale scars on the face and
flanks.

Rig `ungulate_quadruped_v1` (27 joints): `root, pelvis, spine_01,
spine_02, neck, head, jaw, ear_l, ear_r, tail_01, tail_02`, and per side
`thigh, shin, foot, toe` (hind), `upperarm, forearm, hand, finger` (fore).

| Clip | toxodon | ancestral | Locomotion | Notes |
| --- | --- | --- | --- | --- |
| Idle | 3.0 s | 3.0 s | — | breathing, slow look, ear flicks, tail swish |
| Graze | 2.5 s | 2.5 s | — | head down, chewing |
| Walk | 1.133 s | 1.367 s | 900 mm/s | lateral-sequence walk (duty 0.66) |
| Run | 0.733 s | 0.9 s | 2,600 mm/s | heavy transverse gallop (duty 0.40) |
| Charge | 0.6 s | 0.733 s | 4,200 mm/s | head-down gallop (duty 0.36) |
| Attack | 0.8 s | 0.8 s | — | headbutt: rears, swings the head forward and up, contact frame 11 (46%) |
| Windup | 0.8 s | 0.8 s | — | charge anticipation loop: head low, weight back, right fore hoof paws once |
| Hit | 0.367 s | 0.367 s | — | flinch and recover |
| Death | 1.4 s | 1.4 s | — | legs fold, rolls onto the right side, settled from frame 34 |

Registry states `idle, graze, walk, run, attack, windup, charge, hit,
death`; `locomotion_mm_per_s = {walk: 900, run: 2600, charge: 4200}` for
both. The ancestral keeps the same registry speeds; its larger hip gives
longer, slower cycles at those speeds (dynamic similarity, SR12), so it
stays slide-free when played at `ground speed / registry speed`.

## Capybara elder (`capybara_elder`, `rodent_capybara_v1`)

A recipe variant of the capybara: 1.25x length (1.5625 m), a darker
coat with stronger grizzled tips, a grey muzzle, a torn V notch in the left
ear and a few old scars on the face and flanks. Same rig, clips and
registry states and speeds as the capybara.

## Raptor low bite (all three raptor proposals)

New clip `AttackLow` (21 frames, 0.7 s, contact frame 9 = 43%): the raptor
lifts its head with the jaw open, then drives the neck forward and down;
the jaw closes about 1.36 m ahead of the hips and 0.55 m above the ground
(snout 1.43 m / 0.56 m at the 1.8 m reference). Registry state
`attack_low`.

Attack (mid-height, 24 frames, contact frame 7, timing unchanged) and
AttackLow now key **only** `spine_01, spine_02, neck_01, neck_02, head,
jaw, arm_l, forearm_l, hand_l, arm_r, forearm_r, hand_r`. No pelvis, leg
or tail keys: a client can layer them over Walk or Run. Attack's reach,
formerly a 0.21 m pelvis drive, now comes from the spine and neck; its jaw
closes about 1.60 m ahead of the hips and 0.96 m up (was 1.69 m and 0.93 m
with the pelvis drive).

## Measurements

`previews/gait_check.py` (root moved at each clip's locomotion speed):

| Asset / clip | Max stance slip | Lowest skin, last frame |
| --- | ---: | --- |
| toxodon Walk / Run / Charge | 10.5 / 2.2 / 3.8 mm | 0.0 m |
| toxodon Idle, Graze, Attack, Hit, Windup | 0 mm (Windup's paw scrape is deliberate) | 0.0 m |
| toxodon Death | (feet follow the body by design) | +0.010 m |
| ancestral Walk / Run / Charge | 5.1 / 10.2 / 1.6 mm | 0.0 m |
| ancestral Death | (by design) | +0.013 m |
| elder Walk / Run | 2.2 / 13.6 mm | 0.0 m |
| elder Death | (by design) | −0.025 m, lower thigh |

The toxodon headbutt lifts the fore feet up to 0.20 m (the "rear").

| Asset | LOD 0 triangles | Bones | Textures | GLB bytes | Length × height |
| --- | ---: | ---: | ---: | ---: | --- |
| toxodon | 5,600 | 27 | 3 × 1024/512 | 3,462,976 | 2.90 × 1.74 m |
| toxodon_ancestral | 5,600 | 27 | 3 | 3,498,300 | 3.77 × 2.26 m |
| capybara_elder | 7,422 | 25 | 3 | 3,980,408 | 1.56 × 0.80 m |
| raptor_forest / _a / _c | 7,418 | 28 | 3 | 3,739,588 / 3,596,604 / 3,932,168 | 3.83 × 1.80 m |

Heights are the top of the model (withers hump or ears for the toxodon).

## Commands

```sh
python3 tools/assets/cli.py build toxodon toxodon_ancestral capybara_elder raptor_forest raptor_forest_a raptor_forest_c
python3 tools/assets/cli.py registry --check            # revision 117, no findings (122 after the face fix)
PYTHONPATH=tools/assets python3 -m unittest discover -s tools/assets/tests -p 'test_[cgrt]*.py'
blender -b --factory-startup --python tools/assets/previews/gait_check.py -- <report.json> \
  assets/creatures/toxodon/lod0.glb Walk:900,Run:2600,Charge:4200 --feet toe_l,toe_r,finger_l,finger_r
```

Determinism: `build --force capybara_elder toxodon` reproduced the same GLB
bytes (`e7289f65…14e3`, `296badb3…0f4b`); the capybara rebuilt after the
move to the shared blocks is byte-identical (`db31023c…b562`).

## Face fix (2026-12-01)

The owner saw the toxodon's face as deformed and black in game. Both forms
had the same three causes, all in the generator:

- **UVs.** The bilateral `head` region wrapped from the neck seam all the
  way around the blunt muzzle, so angle-based unwrapping crushed the whole
  muzzle front into a sliver of its island: 208 of 506 muzzle faces had
  less than 35% of the median texel density. The bake smeared there and the
  nostril and mouth crevices filled those few texels with near-black.
  The shared `sculpt.unwrap` now takes an optional `face_region` hook (other
  assets are unchanged by default), and the toxodon moves every head face in
  front of authoring depth −0.70 into its own bilateral `muzzle` islands:
  34 low-density muzzle faces remain, all inside the mouth slit.
- **Cage across an open mouth.** The cage stayed flat only around the mouth
  corner; along the rest of the wide slit it stood 4 cm out, so each lip
  baked from the opposite lip across the gap (torn patches and black
  triangles under the nose). `quadruped.body.cage` now takes `mouth_tip`
  and keeps the flat band along the whole mouth line.
- **Sculpt.** A muzzle cone that ran far past the front plane decimated
  into a flat disk of sliver fans, the nostril cuts became slanted holes,
  the 1.2 cm slit stayed open as a black gap, and the eyes sat inside the
  muzzle's flank. The muzzle now ends rounded just past the plane (softer
  planing), a fleshy upper-lip pad rounds over the mouth, the nostrils are
  shallow forward-and-up dents, the slit is 0.8 cm (same width), and the
  eyes stand just proud of the flank under the brows.

Shading: the bare nose pad keeps half the skin relief and is less glossy
(roughness −0.22 instead of −0.40); recipe nose colors are lighter
(toxodon 0.33/0.30/0.27, ancestral 0.24/0.22/0.20). The ancestral keeps its
scars. Rig, bone names, clips and contact frames are unchanged; the length
is the same (the snout front moved 4 mm, so the rescale moves the head and
jaw joints by 0.6–0.9 cm). Renders (not committed):
`.local/evidence/SR/SR13/toxodon-face-{before,after,game-before-after,uv-before,uv-after}.png`.

## Limitations

- The muzzle halves meet at a faint midline seam in close front renders.
- Death poses: the elder's lower thigh presses 2.5 cm into the ground; the
  raptor's (SR12) 4.8 cm.
- The elder's ear notch is small at the game camera distance.
- All rebuilt and new assets await the owner's visual review.
