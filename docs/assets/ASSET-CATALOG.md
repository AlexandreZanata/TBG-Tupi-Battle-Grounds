# Origins model catalog

The [registry](../../assets/registry.json) is the published source of truth.
Run `python3 tools/assets/cli.py list` for the current list or
`python3 tools/assets/cli.py inspect <id>` for exported measurements.

| AF03 asset | Recipe | Rest height | LOD 0 triangles | Usage |
| --- | --- | ---: | ---: | --- |
| `raptor_forest` | [Forest](../../asset_source/creatures/raptor_forest.json) | 1.80 m | 2,176 | Proposed canonical silhouette, local review |
| `raptor_agile` | [Agile](../../asset_source/creatures/raptor_agile.json) | 1.64 m | 2,176 | Narrow torso and longer legs and tail |
| `raptor_robust` | [Robust](../../asset_source/creatures/raptor_robust.json) | 2.05 m | 2,176 | Wider torso and head |

Each uses the same `theropod_light_v1` topology, one material, and one
embedded 512 × 512 PNG. The GLBs are roughly 195 KiB each. The export
provenance sits beside each GLB and records the Blender version,
generator and recipe hashes, and project license. Visual review is pending
and gameplay continues to bind the original mount and forest placeholders.
See the [Blender workflow](BLENDER-DEVELOPMENT.md).
