# SR12 — Slide-free gaits and the capybara

Branch `phase/origins-beta`, 2026-11-30. Host: Linux, Blender 4.5.17 LTS
(factory builds on 2 CPU threads; evidence renders on the RTX 4060 with
OptiX). Renders and gait reports live under `.local/evidence/SR/SR12/` in
the Origins worktree and are not committed (binary evidence, ART-012).
Validation level: work front, per [VALIDATION](../../VALIDATION.md).

## Gait rule

`tools/assets/generators/gait.py` (engine-free, shared by both generators):

- **No slide.** A stance foot moves backward in root space at exactly the
  clip's registry locomotion speed, so a client that plays the clip at
  `ground speed / locomotion speed` keeps the planted foot still.
- **Ground-speed swing.** The swing is a cubic Hermite curve whose end
  velocities equal the stance velocity: the foot leaves and meets the ground
  without a slip or a stomp.
- **Size from the skeleton.** Cycle length follows dynamic similarity
  (Alexander 1976): `stride = 2.12 · h · Fr^0.3`, `Fr = v² / (g · h)`, with
  `h` the hip height measured on the built rig. The coefficient reproduces
  the authored 30-frame Walk of the 1.8 m reference raptor (`h` = 1.104 m),
  so bigger animals from the same generator stride longer and slower and
  smaller ones shorter and quicker; clearances, bob and crouch scale with
  `h` as well. Frame counts are whole, so every loop closes exactly.

## Raptor clips (`theropod_light_pilot_v2`, all three proposals)

| Clip | Frames / seconds | Locomotion | Notes |
| --- | --- | --- | --- |
| Idle | 72 / 2.4 | — | unchanged |
| Walk | 30 / 1.0 | 1,400 mm/s | unchanged timing; Hermite swing, no toe pop at push-off |
| Run | 22 / 0.733 | 3,000 mm/s | new: grounded bird run (duty 0.42), crouched, pitched forward, head steady, tail counter-swing |
| Attack | 24 / 0.8 | — | unchanged; contact frame 7 |
| Hit | 11 / 0.367 | — | new: flinch from and back to the Idle start pose |
| Death | 39 / 1.3 | — | new: knees fold (0.4 s), rolls onto the right side, settled from frame 33 |

Registry states: `idle, walk, run, attack, hit, death`;
`locomotion_mm_per_s = {walk: 1400, run: 3000}`.

## Capybara (`rodent_capybara_v1`, rig `rodent_quadruped_v1`)

The first farm animal: a barrel-bodied rodent with a blunt, flat-faced
square muzzle, high eyes, ears and nostrils, a wet bare rhinarium, short
stout legs (four partly webbed front toes, three hind) and no visible tail.
Coat: reddish-brown, darker back and legs, lighter belly; coarse strands
streak along the body and down the legs with a darker undercoat and
grizzled tips, baked into color, normal and roughness. Two chisel incisors
above and below, rigid to the head and jaw. Same pipeline as the raptor
(SDF sculpt → OpenVDB → decimation → region-seamed UVs → Cycles bakes →
glTF with tangents); the skin-weight, UV-seam and rig helpers moved to
`generators/sculpt/{skinning,unwrap,rigging}.py` and both generators use them.

| Clip | Frames / seconds | Locomotion | Notes |
| --- | --- | --- | --- |
| Idle | 90 / 3.0 | — | breathing, slow look, chewing, ear flicks |
| Graze | 60 / 2.0 | — | head down at the grass, four chews per loop, ear twitch |
| Walk | 15 / 0.5 | 1,200 mm/s | lateral-sequence walk (duty 0.68) |
| Run | 11 / 0.367 | 2,800 mm/s | bounding gallop: hind pair, then fore pair; back flexes and extends |
| Attack | 18 / 0.6 | — | defensive bite lunge; jaw open frames 3–7, closes at contact frame 8 (44%) |
| Hit | 9 / 0.3 | — | flinch, ears flatten, returns to rest |
| Death | 36 / 1.2 | — | legs fold, rolls onto the right side, settled from frame 30 |

Registry states: `idle, graze, walk, run, attack, hit, death`;
`locomotion_mm_per_s = {walk: 1200, run: 2800}`.

## Measurements

`previews/gait_check.py` moves the root at each clip's locomotion speed, as
the client does, and reports the largest drift of a planted ball of the
foot (slip) and the lowest skin point at the last frame. Reports:
`.local/evidence/SR/SR12/gait-raptor_forest.json`, `gait-capybara.json`.

| Asset / clip | Max stance slip | Lowest skin, last frame |
| --- | ---: | --- |
| raptor Walk (1.4 m/s) | 1 mm | 0.0 m |
| raptor Run (3.0 m/s) | 0 mm | 0.0 m |
| raptor Idle, Attack, Hit | 0 mm | 0.0 m |
| raptor Death | (feet leave the ground by design) | −0.048 m, lower thigh pressed into the ground |
| capybara Walk (1.2 m/s) | 7 mm (fore palms) | 0.0 m |
| capybara Run (2.8 m/s) | 7 mm | +0.003 m |
| capybara Idle, Graze, Attack, Hit | 0 mm | 0.0 m (Graze jaw −0.007 m at the grass) |
| capybara Death | (by design) | −0.020 m, lower thigh |

| Asset | LOD 0 triangles | Bones | GLB bytes | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| raptor_forest | 7,418 | 28 | 3,742,636 | `d7d8050c…22a6` |
| raptor_forest_a | 7,418 | 28 | 3,599,656 | `c5fd0b0e…de2f` |
| raptor_forest_c | 7,418 | 28 | 3,935,220 | `58fb58e9…1175` |
| capybara | 7,424 | 25 | 3,838,976 | `db31023c…b562` |

Registry revision 101; `python3 tools/assets/cli.py registry --check` has
no findings. Determinism: `build --force` of all four reproduced the same
GLB bytes, and raptor_forest built after the skinning/UV/rig helpers moved
to `generators/sculpt/` is byte-identical to its build before the move.

## Commands

```sh
python3 tools/assets/cli.py build --force raptor_forest raptor_forest_a raptor_forest_c capybara
blender --background --factory-startup --python tools/assets/previews/gait_check.py -- \
  .local/evidence/SR/SR12/gait-capybara.json assets/creatures/capybara/lod0.glb \
  Walk:1200,Run:2800,Idle:0,Graze:0,Attack:0,Hit:0,Death:0 --feet toe_l,toe_r,finger_l,finger_r
blender --background --factory-startup --python tools/assets/previews/turnaround.py -- \
  .local/evidence/SR/SR12/renders capybara=assets/creatures/capybara/lod0.glb --gpu --scale 0.4 \
  --center 0,-0.12,0.30 --views side,threequarter,front,back,wireframe \
  --clips "Walk:0,4,8,12;Run:0,3,6,9;Graze:0,15,30;Attack:0,6,8,12;Hit:3;Death:10,20,30,36"
(cd tools/assets && python3 -m unittest tests.test_gait tests.test_theropod tests.test_capybara)
```

## Limitations

- Registry bindings wait for the gameplay catalog: the recipes name
  `capybara` (creature) and `starter-mount-adult` / `starter-mount-alpha`
  (mounts, on raptor_forest), but the factory refuses to publish a binding
  the catalog does not list (C014-I06). Rebuild `raptor_forest capybara`
  once those definitions exist; the GLB bytes do not change.
- A tiny decimation fold remains beside one capybara nostril (about 5 mm,
  invisible from the game camera).
- Death settles 2–5 cm of the lower thigh into the ground (flesh
  compression); the lying tail floats up to 9 cm in its middle.
- Visual review stays pending for every rebuilt asset (ART-012).
