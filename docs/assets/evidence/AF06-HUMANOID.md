# AF06 — Base human evidence

Branch `phase/origins-beta`, 2026-12-01, Blender 4.5.17 LTS headless on
Linux. The owner asked for a base human who mounts the raptor like a horse,
walks on the ground and dismounts (ADR-0027 makes it gameplay).

## Generator

`humanoid_base_v1` (`tools/assets/generators/humanoid/`) follows the
Stylized Realism sculpt-and-bake pipeline of the raptor, capybara and
toxodon. A 1.75 m reference adult in an A-pose (arms 45 degrees down) is
built from signed-distance masses: torso, neck and a face of brow,
cheekbones, a square jaw, nose, lips, chin, ears, carved eye sockets with
eyeballs and upper lids, and a bowl-cut hair cap with a fringe and side
locks. Each mass names its joints and a group, so a limb takes body weights
only through its root mass (the deltoid, the upper thigh). The runtime
surface is decimated once, its UV islands are cut on the reference body
(the face has its own islands), and color, normal, roughness and occlusion
are baked at 1,024 px from a procedural paint.

The design is original prehistoric-fantasy South American: a sleeveless
woven tunic with a round neck, red and black stepped bands at the neckline
and the mid-thigh hem, a leather belt, leather bracers and shin wraps over
simple sandals, urucum-red stripes on the cheeks and bands on the upper
arms, and short black hair. It depicts no real person and uses no brand.

## Skeleton and sockets

The Game Rig is the 27 joints of ART-004 (`root`, `pelvis`, three spine
joints, `neck`, `head`, and per side clavicle, upper arm, forearm, hand,
thumb, fingers, thigh, shin, foot and toe). Sockets keep the asset axes:

| Socket | Joint | Rest position (glTF, m) |
| --- | --- | --- |
| `socket_seat` | `pelvis` | (-0.006, 0.835, -0.014): the saddle contact between the thighs |
| `socket_weapon_left`, `socket_weapon_right` | `hand_l`, `hand_r` | (±0.603, 0.996, -0.011) |
| `socket_head` | `head` | (0.000, 1.749, 0.010) |
| `socket_back` | `spine_03` | (0.000, 1.359, -0.110) |
| `socket_hip` | `pelvis` | (0.172, 0.994, -0.005) |

## Clips

| State | Clip | Loop | Length | Notes |
| --- | --- | --- | --- | --- |
| `idle` | Idle | yes | 2.4 s | arms at the sides, breathing, weight shift |
| `walk` | Walk | yes | 1.067 s | 1.4 m/s, planted stance feet, heel-off, opposite arm swing |
| `run` | Run | yes | 0.733 s | 3.6 m/s, flight phase, bent pumping arms |
| `hit` | Hit | no | 0.4 s | flinch back, returns to the first Idle pose |
| `death` | Death | no, holds | 1.6 s | knees buckle, falls back, lies still |
| `mount` | Mount | no | 1.4 s | seat space, see below |
| `dismount` | Dismount | no | 1.1 s | seat space, see below |
| `ride_idle` | RideIdle | yes | 2.0 s | seated, right hand on the horn, left on the thigh |
| `ride_run` | RideRun | yes | 0.733 s | the raptor's Run cycle, two bounces, forward lean |

On-foot clips stand in ground space with the root at the feet, in place.
Mounted clips are in seat space (ART-007-I07): with the rest `socket_seat`
on the mount's `socket_rider`, RideIdle and RideRun keep the pelvis on the
seat and the feet in the stirrups. Mount starts, and Dismount ends, standing
on the ground H_ref = 1.48 m below the seat and S = 0.85 m to the mount's
left (+X in the asset frame), facing forward in the first Idle pose. Mount
steps in and turns toward the raptor, grips the horn and the cantle, puts
the left foot in the stirrup, stands up, swings the right leg over and
settles; Dismount reverses it, stepping down with the right foot first.
Mount and Dismount match the rider's `mount_ticks` (28) and
`dismount_ticks` (22) at 20 Hz, and the rider's `dismount_offset_cm` (85).

## Body variations

The generator takes `height_m`, `shoulder_scale`, `hip_scale` and `build`.
A variation moves the canonical runtime vertices through their skin weights:
torso widths change with height, limbs follow their root joint and swell or
slim around their bones, and the body scales to its height. The variation
sculpt is rebuilt from warped masses for the bake. A second body (1.62 m,
shoulders 0.90, hips 1.08, build 0.90) built from the same generator and
compared with the published base:

| Check | Base | Variation |
| --- | --- | --- |
| Height | 1.771 m | 1.638 m |
| Triangles, vertices | 4,698, 3,120 | 4,698, 3,120 |
| Index buffer hash | `8dbfb97c5f8e1c23` | `8dbfb97c5f8e1c23` |
| UV hash | `ef41d4fe05a958a8` | `ef41d4fe05a958a8` |
| Joints and hierarchy hash | `827a93d9a0051730` | `827a93d9a0051730` |
| Structural checks | passed | passed |

Only `human_base` is published.

## Published asset

`assets/characters/human_base/lod0.glb`, bound to the `rider` definition
(ADR-0027), rig `humanoid_v1`, 4,698 triangles (budget 5,000), one
material and one primitive, three textures.

## Limitations

- Hands are mittens with one finger mass and a thumb (ART-004 v1); faces
  are readable at the game camera, not at portrait distance.
- The hair is a cap with a fringe; no strands or cards.
- Rider poses were authored against `raptor_forest` at scale 1. The client
  scales the mount per Evolution form; the seat moves with the socket, but
  the stirrups and the ground in Mount and Dismount stay at the base
  form's distances (the client compensates the height, ADR-0027).
- No LODs yet (AF08). Visual review is pending.
