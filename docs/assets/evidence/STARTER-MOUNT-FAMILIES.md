# Starter mount families: Parasaurolophus and Triceratops

Branch `phase/origins-starter-paths`, 2026-12-05, Blender 4.5.17 LTS headless on Linux.
Two original herbivore mount families (ADR-0049 starter lines) from the procedural Asset
Factory: three Evolution forms each, every form its own export at in-game size (client
scale 1.0), plus one fitted saddle per form.

## Pipeline

`generators/herbivore_mount` adapts the ADR-0042 Prehistoric Wildlife pipeline to ridden
ornithischians: the parametric quadruped skeleton and SDF masses (hoofed digits, a neural
ridge that keeps the back level under the saddle, a deep tail hanging below the vertebrae,
caudofemoral muscles), OpenVDB polygonize, cover-weight paint and one procedural hide
(`shading.py`: dorsal green or umber, ochre or olive flanks, pale countershaded belly,
soft bands, mottle, keratin and skin roughness), decimated LOD0 skinned from mass
ownership, Cycles bake (1024 px color/normal, 512 px ORM), LOD1/LOD2 with 512/256 px maps,
the 30-bone quadruped Game Rig, `socket_saddle`/`socket_rider` ray cast on the back
(`sockets.py`) and the mount clip set (`motion.py`). Species packages add anatomy:
`parasaurolophus` (hollow crest fused to the skull roof, broad keratin bill, hoofed
mittens) and `triceratops` (deep skull, hooked rostral, keratin brow and nasal horns on
rugose bases, solid frill with epoccipitals, epijugals). Family tables live in
`parasaurolophus_family.py` and `triceratops_family.py` (lengths, seat station, saddle
fit, speeds, strike contacts); saddles reuse the rigid equipment builder with per-form fit.

## Published assets

| Form (world key) | Tris LOD0/1/2 | Height × length × half-width (m) | `socket_rider` (m) | Walk / Run (s) |
|---|---|---|---|---|
| `parasaurolophus_young` (`parasaurolophus`) | 9198 / 4398 / 1798 | 1.38 × 4.15 × 0.32 | 1.352 | 1.033 / 0.767 |
| `parasaurolophus_adult` (`parasaurolophus-adult`) | 9198 / 4398 / 1798 | 1.72 × 4.77 × 0.37 | 1.508 | 1.100 / 0.800 |
| `parasaurolophus_alpha` (`parasaurolophus-alpha`) | 9198 / 4398 / 1798 | 2.00 × 5.37 × 0.45 | 1.696 | 1.167 / 0.867 |
| `triceratops_young` (`triceratops`) | 9200 / 4400 / 1800 | 1.63 × 4.07 × 0.48 | 1.438 | 1.067 / 0.800 |
| `triceratops_adult` (`triceratops-adult`) | 9194 / 4398 / 1800 | 1.86 × 4.65 × 0.57 | 1.587 | 1.133 / 0.833 |
| `triceratops_alpha` (`triceratops-alpha`) | 9196 / 4398 / 1800 | 2.06 × 5.34 × 0.67 | 1.751 | 1.200 / 0.900 |

Every form: 30 bones, 1 material, 3 textures (color/normal/ORM), clips Idle 3.6 s, Walk,
Run, Attack, AttackLow, Hit 0.4 s, Death 1.7 s; LOD0 3.4–3.8 MB. Attack and AttackLow key
only the upper body and tail (12 channels) so they layer over locomotion. Contact frames
(30 Hz): Parasaurolophus Attack 0.733 s, contact 0.333 s; AttackLow 0.767 s, contact
0.367 s. Triceratops Attack 0.833 s, contact 0.400 s; AttackLow 0.900 s, contact 0.433 s.
All inside the 1.0 s strike cooldown. Registry speeds: Parasaurolophus run 2800 / walk
1300 mm/s, Triceratops run 2600 / walk 1250 mm/s.

Saddles (`*_saddle`): 648 tris, 1 material, about 95 KB, sockets `socket_seat`,
`socket_stirrup_left/right`, `socket_saddle_horn`; seat lift 0.025/0.030/0.035 m
(Parasaurolophus) and 0.040/0.045/0.050 m (Triceratops), stirrups at x = 0.47/0.49/0.52
and 0.52/0.59/0.65 m, outside the measured barrel plus blanket.

## Measured contacts (Walk/Run, `gait_check.py --markers`)

The same measurement reproduces the client's Ankylosaurus constants on
`ankylosaurus_moss` (duty 0.604/0.358, fore duty 0.496/0.367, fore onsets
[[0.267, 0.758], [0.55, 0.05]], touchdown [0.075, 0.05], toe 0.119 m).

| Form | duty | fore duty | fore onsets (walk, run) | touchdown | toe / finger (m) |
|---|---|---|---|---|---|
| Parasaurolophus young | 0.536, 0.333 | 0.294, 0.217 | [0.371, 0.879], [0.617, 0.108] | 0.065, 0.067 | 0.0505 / 0.0325 |
| Parasaurolophus adult | 0.568, 0.367 | 0.318, 0.233 | [0.371, 0.871], [0.617, 0.117] | 0.061, 0.050 | 0.0556 / 0.0374 |
| Parasaurolophus alpha | 0.607, 0.367 | 0.321, 0.225 | [0.386, 0.886], [0.617, 0.117] | 0.043, 0.050 | 0.0696 / 0.0483 |
| Triceratops young | 0.477, 0.317 | 0.461, 0.275 | [0.250, 0.750], [0.558, 0.058] | 0.094, 0.083 | 0.0715 / 0.0618 |
| Triceratops adult | 0.493, 0.325 | 0.471, 0.287 | [0.243, 0.743], [0.558, 0.050] | 0.088, 0.083 | 0.0857 / 0.0749 |
| Triceratops alpha | 0.507, 0.317 | 0.472, 0.296 | [0.250, 0.750], [0.558, 0.058] | 0.083, 0.075 | 0.0969 / 0.0849 |

Fore onsets are relative to the left hind touchdown, as in the client table. The gait
plan is the paleo quadruped default (walk duty 0.70, onsets hind_l 0 / fore_l 0.25 /
hind_r 0.5 / fore_r 0.75; run duty 0.50, fore_r 0.06 / fore_l 0.56); the measured support
is shorter because the heel roll lifts the ball at both ends of stance. Planted slip is at
most 9 mm on every foot.

## QA

Commands (all from the repository root; builds under the asset lock):

```sh
python3 tools/assets/cli.py build <asset>            # 12 assets, published
python3 tools/assets/cli.py validate <asset>          # rc 0, no findings
python3 tools/assets/cli.py inspect <asset> [--lod]   # rc 0, no findings, LOD0-2
python3 tools/assets/cli.py preview <asset>           # 12 previews
python3 tools/assets/cli.py registry --check          # rc 0, findings []
python3 tools/assets/world_surfaces/bake.py           # needs NumPy/Pillow, so no -S
python3 -S tools/assets/world_surfaces/bake.py --check  # rc 0: 392 GLBs, 293 tails, 1032 chains
(cd tools/assets && PYTHONPATH=. python3 -m unittest tests.test_starter_mounts tests.test_recipes)  # 10 OK
blender -b --factory-startup --python tools/assets/previews/{turnaround,gait_check,measure_flank,mounted,body_extents}.py -- ...
python3 tools/assets/previews/fit_body_capsules.py mesh_slices.json
```

The world mip pack gains exactly the 24 new GLBs (18 creature LODs, 6 saddles).

Renders (local, `.local/asset-factory/mounts/qa/`): `turn/` side, three-quarter and front
of all six forms and adult clip frames; `mounted/<form>/` with `human_base` on every form
(idle left/front/three-quarter, walk, run, attack, close). Portraits
`assets/ui/icons/<form>.png` (256 px) and saddle icons `assets/ui/field-kit/<saddle>.png`
(128 px) from `render_icons.py` (`--field-kit`).

## Limitations

- Death collapses the leg on the ground side through the soil on Triceratops (shin skin
  7–11 cm below ground at the last frame); Parasaurolophus alpha 1 cm.
- Parasaurolophus fore feet support only about 30 % of the walk (heel roll on the long
  hand); the client reads the measured values above.
- `mounted.py` has no leg IK: the rider's legs follow RideIdle, so the shots check seat,
  saddle and stirrup placement, not the client's leg solve.
- No LOD3; LOD0–LOD2 ship. Portraits and visual direction await owner review.
- The visual correspondence contract entry (`docs/ui/DESKTOP-UI-CONTRACT.md`) and the
  client's MountProfile, Contacts and `content/physics/bodies.json` values are left to the
  integrating change; this front only measured them.
