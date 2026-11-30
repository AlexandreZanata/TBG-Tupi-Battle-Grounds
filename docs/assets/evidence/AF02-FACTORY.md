# AF02 — Asset factory evidence

## Environment

Linux x86-64, Python 3.12.2, Blender 4.5.17 LTS with its bundled
`Khronos glTF Blender I/O v4.5.51`, run through `TBG_BLENDER` from a
temporary location. Source: branch `phase/af00-asset-contracts`.

## Commands and results

```sh
python3 tools/assets/cli.py doctor
python3 tools/assets/cli.py build --changed
python3 tools/assets/cli.py build --changed --force
python3 tools/assets/cli.py validate --all
python3 tools/assets/cli.py registry --check
python3 tools/assets/cli.py preview fixture_rig_probe
python3 -m unittest discover -s tools/assets/tests -t tools/assets
```

- `doctor` reported Python, Blender, the exporter, the directories and
  the registry as ready and exited 0.
- `build` published three fixtures. A second `build --changed` reported
  all of them `up_to_date`.
- Two `build --changed --force` runs reproduced identical bytes for every
  file, and the registry file did not change.
- `validate --all` reported `passed` for each asset and
  `registry --check` reported no finding at revision 5.
- `preview` wrote front, side, back, perspective and wireframe images.
  An agent inspected the perspective and wireframe renders. The first
  version framed the model badly because the importer adds a hidden helper
  mesh. The renderer now frames only what renders.
- The unit suite reported `Ran 26 tests` and `OK`. Without Blender it
  reported 25 passed and 1 skipped with the reason stated.

| Asset | Triangles | Vertices | Joints | Clips | Sockets | Bytes |
| --- | ---: | ---: | ---: | --- | --- | ---: |
| `fixture_orientation_probe` | 48 | 96 | 0 | — | — | 4,732 |
| `fixture_rig_probe` | 100 | 200 | 4 | `Idle` 2.0 s, `Wave` 1.0 s | `socket_tip` | 16,752 |
| `fixture_rig_probe_tall` | 100 | 200 | 4 | `Idle`, `Wave` | `socket_tip` | 16,812 |
| `placeholder_starter_mount` | 84 | 168 | 0 | — | — | — |
| `placeholder_forest_creature` | 60 | 120 | 0 | — | — | — |

The two placeholders were added after the first evidence run, with the
`blockout_biped_v1` template. Their byte sizes are in the registry. An
agent inspected the mount's perspective render: a tailed box biped with a
rider block, plainly stand-in art.

The orientation probe's exported bounds are `(-0.1, -0.1, -0.1)` to
`(0.5, 2.0, 1.0)` in glTF space, which matches its declared axes.

## Rejections exercised

Each row is a test that fed a defective input and received the listed code.

| Defect | Code |
| --- | --- |
| Front marker on the wrong side, or up and front swapped | `orientation.marker` |
| Mirrored mesh | `mesh.inverted`, `orientation.bounds` |
| Transformed root | `orientation.root_transform` |
| External buffer, injected extension | `glb.external_uri`, `glb.extension` |
| Tightened triangle ceiling, truncated file | `budget.exceeded`, `glb.unreadable` |
| Renamed joint | `rig.bones`, `sockets.missing` |
| Renamed clip, clip animating `root` | `animations.clips`, `animations.channel` |
| Scaled socket | `sockets.scale` |
| Out-of-range, unknown or code-like recipe fields | `recipe.invalid` |
| Registry defects in 19 shared vectors | The class recorded per vector |

One test expectation was wrong when first written, about a renamed joint,
and was corrected to match the validator's actual and intended behavior.

## Limitations

One host, one Blender build and one operating system. The byte identity
claim covers that environment only. The templates are boxes and a tube, so
organic meshes, textures, IK and LODs are untested. The Blender copy is
temporary: when it disappears `doctor` exits 3 until `TBG_BLENDER` points
to a permanent installation.
