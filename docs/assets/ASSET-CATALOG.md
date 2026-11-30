# Origins model catalog

The [registry](../../assets/registry.json) is the published source of truth.
Run `python3 tools/assets/cli.py list` for the current list or
`python3 tools/assets/cli.py inspect <id>` for exported measurements.

## Stylized Realism pilot (template `theropod_light_pilot_v2`)

| Asset | Recipe | Rest height | LOD 0 triangles | GLB | Usage |
| --- | --- | ---: | ---: | ---: | --- |
| `raptor_forest_a` | [A, natural](../../asset_source/creatures/raptor_forest_a.json) | 1.80 m | 7,418 | 3.4 MiB | Art proposal A |
| `raptor_forest` | [B, semi-realistic](../../asset_source/creatures/raptor_forest.json) | 1.80 m | 7,418 | 3.5 MiB | Offline prototype pilot; art proposal B |
| `raptor_forest_c` | [C, fantastic](../../asset_source/creatures/raptor_forest_c.json) | 1.80 m | 7,418 | 3.7 MiB | Art proposal C |

The three share topology, the 28-joint Game Rig and Idle, Walk and
Attack; each has one material with 1024 px color and normal maps and a
512 px ORM map. [ADR-0022](../decisions/ADR-0022-stylized-realism.md) ·
[SR pipeline](../sr/PIPELINE.md)

## Ancestral Forest kit (SR05)

| Asset | Template | LOD 0 triangles | GLB | Textures |
| --- | --- | ---: | ---: | --- |
| `forest_tree_a`, `forest_tree_b` | `env_tree_v1` | 1,948 / 1,950 | 935 KiB each | 512 px color and normal, 256 px ORM |
| `forest_rock_a`, `forest_rock_b` | `env_rock_v1` | 280 each | 164 / 155 KiB | 256 px color and normal, 128 px ORM |
| `forest_log_a` | `env_log_v1` | 290 | 222 KiB | 256 px color and normal, 128 px ORM |
| `forest_shrub_a` | `env_shrub_v1` | 280 | 172 KiB | 256 px color and normal, 128 px ORM |
| `forest_fern_a` | `env_fern_v1` | 70 | 8 KiB | Vertex colors only |
| `forest_grass_a` | `env_grass_v1` | 36 | 6 KiB | Vertex colors only |

## AF03 presets (template `theropod_light_v1`)

| AF03 asset | Recipe | Rest height | LOD 0 triangles | Usage |
| --- | --- | ---: | ---: | --- |
| `raptor_agile` | [Agile](../../asset_source/creatures/raptor_agile.json) | 1.64 m | 2,176 | Narrow torso and longer legs and tail |
| `raptor_robust` | [Robust](../../asset_source/creatures/raptor_robust.json) | 2.05 m | 2,176 | Wider torso and head |

Each uses the same `theropod_light_v1` topology, one material, and one
embedded 512 × 512 PNG. The static agile and robust GLBs are roughly
195 KiB each. The v1 forest pilot (2,176 triangles, 363 KiB) is kept in
Git history and in the SR baseline evidence. The provenance file beside each GLB records the Blender
version, generator and recipe hashes, and project license. The online
mount and forest creature use their registry placeholders. Visual
sign-off remains open.
[Blender workflow](BLENDER-DEVELOPMENT.md) · [Prototype report](../phases/RAPTOR-PROTOTYPE-01-REPORT.md)
