# AF07 — Sockets, saddle and rider evidence

Branch `phase/origins-beta`, 2026-12-01, Blender 4.5.17 LTS headless on
Linux. The owner asked for a mount for the raptor and a base human that
climbs on, walks on the ground and climbs off (ADR-0027 makes dismounting
real gameplay). This phase delivers the asset half; the client composes the
rider and saddle by sockets.

## Raptor sockets

The Stylized Realism raptor template (`theropod_light_pilot_v2`) exports
two ART-007 sockets under `spine_01`. Their place comes from the built mesh:
`socket_saddle` sits on top of the back at 37% along `spine_01` from the
hip toward the chest, and `socket_rider` sits on the saddle's seat
`generators.mounting.SADDLE_SEAT_M` (5.5 cm) above it. Both keep the asset
axes (+Y up, +Z front, +X the raptor's left).

| Asset | Socket | Rest position (glTF, m) | Height above ground |
| --- | --- | --- | --- |
| `raptor_forest` | `socket_saddle` | (0.000, 1.425, -0.161) | 1.425 m |
| `raptor_forest` | `socket_rider` | (0.000, 1.480, -0.161) | 1.480 m (H_ref) |

The seat sits 0.16 m behind the body center, 0.16 m in front of the hip
joint, over the center of mass. `raptor_forest`, `raptor_forest_a` and
`raptor_forest_c` were rebuilt (ART-007-I01); their meshes, clips and
contact frames are unchanged. `raptor_agile` and `raptor_robust` use the
older `theropod_light_v1` blockout template and were not rebuilt; they are
not mount forms.

## Raptor saddle

`raptor_saddle` (`equipment_saddle_v1`) is one rigid mesh with one
material, origin at its attachment point, attached at `socket_saddle`
(registry `attach`: socket mode, rig `theropod_light_v1`, socket `saddle`).
It is shaped to the back measured on `raptor_forest`: a woven blanket with
a red and black stepped-diamond band, a leather seat with a front horn and a
cantle, a girth closing under the belly, and leathers to stirrups 0.72 m
below the seat. Every part is a closed shell (ART-003-I01).

| Metric | Value | Budget |
| --- | --- | --- |
| Triangles | 648 | 800 |
| Materials, primitives | 1, 1 | 1, 1 |
| Bytes | 95,956 | 393,216 |
| Textures | 256 px color and normal, 128 px ORM | 1,024 px |

## Composition renders

`tools/assets/previews/mounted.py` imports the published raptor, saddle
and rider, parents the saddle to `socket_saddle` and places the rider so its
rest `socket_seat` sits on `socket_rider`, then renders with Cycles (renders
under `.local/evidence/AF07/`, not committed).
