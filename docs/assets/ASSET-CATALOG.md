# Origins model catalog

The [registry](../../assets/registry.json) is the published source of truth.
Run `python3 tools/assets/cli.py list` for the current list or
`python3 tools/assets/cli.py inspect <id>` for exported measurements.

| AF03 asset | Recipe | Rest height | LOD 0 triangles | Usage |
| --- | --- | ---: | ---: | --- |
| `raptor_forest` | [Forest](../../asset_source/creatures/raptor_forest.json) | 1.80 m | 2,176 | 28-joint Game Rig, Idle, Walk and Attack for the offline prototype |
| `raptor_agile` | [Agile](../../asset_source/creatures/raptor_agile.json) | 1.64 m | 2,176 | Narrow torso and longer legs and tail |
| `raptor_robust` | [Robust](../../asset_source/creatures/raptor_robust.json) | 2.05 m | 2,176 | Wider torso and head |

Each uses the same `theropod_light_v1` topology, one material, and one
embedded 512 × 512 PNG. The static agile and robust GLBs are roughly
195 KiB each. The forest pilot GLB includes its skin and three clips. It
is roughly 363 KiB. The provenance file beside each GLB records the Blender
version, generator and recipe hashes, and project license. The online
mount and forest creature use their registry placeholders. Visual
sign-off remains open.
[Blender workflow](BLENDER-DEVELOPMENT.md) · [Prototype report](../phases/RAPTOR-PROTOTYPE-01-REPORT.md)
