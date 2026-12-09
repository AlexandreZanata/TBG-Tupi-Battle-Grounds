# ART-011 — GLB export

**ID** — `ART-011`

**Version** — 0.1.0

**Status** — Partially implemented. The export profile, registry schema v1 and the orientation fixture are verified on native Linux. Windows and desktop web are pending.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Generators, the factory CLI, validators, the client asset registry and the Asset Lab.

## Objective and scope

Define the coordinate spaces, the delivered file, its node structure and the
presentation registry that names every file. The registry is the
presentation manifest required by [C014](../../contracts/C014-content-and-assets.md).
Mesh, skeleton, clip, socket, material, budget, validation and recipe rules
belong to ART-003 through ART-010, ART-012 and ART-013.

## Inputs and outputs

- **Input** — A Blender scene built by a template: one `asset_root` empty,
  meshes, an optional Game Rig, actions and socket empties.
- **Output** — `assets/<type directory>/<asset id>/lod<N>.glb`, a
  `provenance.json` beside it and one registry entry in
  [`assets/registry.json`](../../../assets/registry.json).

## Data format

### Coordinate spaces

| Space | Up | Asset front | Asset left | Unit | Handedness |
| --- | --- | --- | --- | --- | --- |
| Blender authoring | +Z | −Y | +X | 1 unit = 1 m | Right |
| glTF file | +Y | +Z | +X | meter | Right |
| Origins presentation (proposed) | +Y | Yaw from the C007 facing index | — | 1 world unit = 1 m = 100 simulation cm | Right |

The proposed presentation mapping places simulation `(xCm, zCm)` at world
`(xCm / 100, 0, zCm / 100)` and turns the asset root by `facing × 45°` about
+Y. That carries the asset front to the direction
[C007](../../contracts/C007-wire-protocol.md) assigns to each index: 0 toward
+Z and 2 toward +X. [C022](../../contracts/C022-rendering-and-presentation.md)
and P08 own the final mapping.

### File structure

One GLB with a single scene and a single root node named `asset_root` with
an identity transform. A skinned asset has a `rig` node whose joints carry
the family bone names, a skinned mesh node and socket nodes below joints.
Buffers and images are embedded. `extensionsUsed` and `extensionsRequired`
are empty in v1. Cameras and lights are not exported.

### Registry schema v1

Top-level keys are exactly `schema_version` (1), `revision` (positive
integer that grows with every published change), `assets` (object keyed by
asset ID) and `retired` (sorted list of IDs that may never be reused).

| Entry field | Rule |
| --- | --- |
| `type` | `character`, `creature`, `environment`, `equipment` or `fixture`. It selects the directory `characters`, `creatures`, `environment`, `equipment` or `fixtures`. |
| `rig` | Skeleton family ID. Required for `character` and `creature` unless `placeholder` is true, optional for `fixture`, forbidden for `environment` and `equipment`. |
| `placeholder` | Boolean. True marks intentional stand-in art. |
| `visual_review` | `pending` or `approved` under ART-012. |
| `license` | SPDX or `LicenseRef-` identifier under ART-014. |
| `provenance` | `{path, sha256}` for `<directory>/<id>/provenance.json`. |
| `definitions` | List of `{kind, id}` gameplay definitions this asset presents. `kind` is `creature`, `mount` or `region`. |
| `lods` | `lod0` to `lod3`, contiguous from `lod0`. Each is `{path, media_type, bytes, sha256, triangles}` with path `<directory>/<id>/lod<N>.glb` and media type `model/gltf-binary`. |
| `animations` | Optional. State key to clip name, under ART-006. |
| `locomotion_mm_per_s` | Optional. Authored ground speed per locomotion state, in integer millimeters per second. |
| `sockets` | Optional. Socket key to node name `socket_<key>`, under ART-007. |
| `attach` | Required for `equipment` only. `{mode: "socket", socket, rigs}` or `{mode: "skinned", rigs}`, under ART-008. |

```json
{
  "schema_version": 1,
  "revision": 7,
  "retired": [],
  "assets": {
    "raptor_forest": {
      "type": "creature",
      "rig": "theropod_light_v1",
      "placeholder": false,
      "visual_review": "pending",
      "license": "LicenseRef-TBG-Visible-Attribution-1.0",
      "provenance": { "path": "creatures/raptor_forest/provenance.json", "sha256": "<64 hex>" },
      "definitions": [{ "kind": "creature", "id": "forest-creature" }],
      "lods": {
        "lod0": {
          "path": "creatures/raptor_forest/lod0.glb",
          "media_type": "model/gltf-binary",
          "bytes": 1024,
          "sha256": "<64 hex>",
          "triangles": 12
        }
      },
      "animations": { "idle": "Idle", "walk": "Walk" },
      "locomotion_mm_per_s": { "walk": 1400 },
      "sockets": { "rider": "socket_rider" }
    }
  }
}
```

The numbers above only show the format. Real values come from the exported
file. The canonical encoding is ASCII JSON with sorted keys, two-space
indentation and one trailing newline.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-011-I01` | Author every asset in Blender with +Z up, its front toward −Y and its left toward +X, at real size in meters. |
| `ART-011-I02` | Export with the +Y-up conversion and applied object transforms. `asset_root` keeps an identity transform in the file. |
| `ART-011-I03` | The file is in meters. The presentation mapping from simulation centimeters and facing is proposed here and fixed by C022. No value flows from an asset back into simulation. |
| `ART-011-I04` | The asset origin is the ground point under the center of its gameplay footprint. Equipment has its origin at its attachment point under ART-007. |
| `ART-011-I05` | The orientation fixture passes at generation and in the running client on each target before any asset is trusted there. No loader coordinate conversion is enabled unless the fixture proves the same observed result. |
| `ART-011-I06` | A published file is one self-contained GLB with no external URI, no required extension, no camera and no light. |
| `ART-011-I07` | Node names are unique in a file. Joint, socket and clip names match their family exactly. |
| `ART-011-I08` | The registry is the only way the client discovers assets. Every referenced file is listed with its byte length and SHA-256. Paths are relative, normalized, at most 128 bytes, stay inside the asset's own directory and never use a scheme, drive, backslash or upward segment. |
| `ART-011-I09` | Both the factory and the client reject the whole registry on an unsupported version, malformed or oversized input, a duplicate key at any depth, an unknown or missing field, an invalid ID or an unsafe path. Both classify the shared vectors alike. |
| `ART-011-I10` | A gameplay definition is bound by at most one asset, and every binding names a definition in the checked gameplay catalog. The registry carries no gameplay value. A presentation edit never changes the gameplay catalog digest (C014-I06). |
| `ART-011-I11` | Asset IDs match `[a-z][a-z0-9_]{0,63}`, a subset of the C014 key grammar, in one namespace. An ID keeps its type and rig for life. A removed ID moves to `retired` and is never reassigned. |

### Orientation fixture

`fixture_orientation_probe` is a body cube with three arms of different
lengths and four marker nodes. In glTF space the markers are `probe_origin`
`(0, 0, 0)`, `probe_front` `(0, 0, 1.0)`, `probe_up` `(0, 2.0, 0)` and
`probe_left` `(0.5, 0, 0)`. Distinct lengths expose swapped axes and signs
expose mirroring. Three independent observers check it: the generator
authors it in Blender space, the factory reads the exported bytes, and the
client reports marker positions after instancing.

| Simulated pose | `probe_origin` | `probe_front` | `probe_up` | `probe_left` |
| --- | --- | --- | --- | --- |
| `(0, 0)` cm, facing 0 | `(0, 0, 0)` | `(0, 0, 1)` | `(0, 2, 0)` | `(0.5, 0, 0)` |
| `(300, 500)` cm, facing 2 | `(3, 0, 5)` | `(4, 0, 5)` | `(3, 2, 5)` | `(3, 0, 4.5)` |

## Limits and open decisions

Proposed limits are 1 MiB (384 KiB before ADR-0068's frontier assets, 256 KiB before ADR-0056's
wear modules) and 1,024 assets for the
registry, 16 KiB for a provenance record and 32 MiB for any single GLB. Budgets per asset type
are in ART-010.

- The client checks registry structure and file paths. It does not hash
  files at load time. Generation and CI verify every hash. A runtime hash
  policy needs a measured cost first.
- Sharing textures or clips between LOD files through external buffers is
  an AF08 decision that needs loader evidence on all three targets.
- The gameplay catalog names compass facings with +Z as north and +X as
  east. Seen from above in a right-handed +Y-up frame, that progression
  runs counter-clockwise, while C007 words it as clockwise. The axis
  definition is unambiguous and the fixture pins it. P08 should choose its
  top-down map convention knowing this.

## Compatibility

A client supports an explicit set of schema versions, currently `{1}`, and
rejects any other. Any field change bumps `schema_version`. Durable state
stores gameplay content IDs under C014 and never an asset ID, so an asset
change cannot invalidate a save. A future feature that persists appearance
must store stable asset IDs and honor `retired`.

## Errors

| Class | Meaning |
| --- | --- |
| `json.too_large`, `json.malformed` | Oversized input, invalid syntax, non-ASCII bytes or a duplicate key. |
| `registry.unsupported_version` | `schema_version` is outside the supported set. |
| `registry.unknown_field`, `registry.malformed` | A field is missing, unknown or has an invalid value. |
| `registry.invalid_id`, `registry.retired_id` | An ID breaks the grammar or reuses a retired ID. |
| `registry.unsafe_path` | A path leaves the asset's directory or is not normalized. |
| `registry.dangling_reference` | A binding is duplicated or names no catalog definition. |
| `asset.file_missing`, `asset.hash_mismatch`, `asset.size_exceeded` | A listed file is absent, differs from its record or exceeds its bound. |

A rejected registry leaves every asset unavailable, and the client follows
the missing-asset policy in ART-012.

## Acceptance and required tests

- Factory: `python3 -m unittest discover -s tools/assets/tests -t tools/assets`
  covers the schema, paths, bindings, file hashes and the fixture's axes,
  mirroring, root transform, external data and extension rejections.
- Client: `cargo test --locked -p tbg-world-client --test af01_registry_contract`
  covers the shared vectors, the published registry and input bounds.
- Running client: the Asset Lab report for both poses in the table above.

## Implementation paths

[`exporters/gltf.py`](../../../tools/assets/exporters/gltf.py),
[`factory/registry.py`](../../../tools/assets/factory/registry.py),
[`validators/glb.py`](../../../tools/assets/validators/glb.py),
[`assets/registry.rs`](../../../crates/tbg-world-client/src/assets/registry.rs) and
the [shared vectors](../../../tools/assets/tests/vectors/registry.json).

## Evidence and limitations

[AF02 evidence](../evidence/AF02-FACTORY.md) records the export and the
factory-side checks. [AF01 and AF09 evidence](../evidence/AF01-AF09-CLIENT.md)
records the observed client positions for both poses on native Linux with
Bevy 0.20.1, whose glTF loader leaves coordinate conversion disabled by
default. Windows and desktop web have no evidence. The fixture proves axes
and handedness. It does not prove material, skinning or animation parity.
