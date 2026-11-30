# ART-009 — Materials and textures

**ID** — `ART-009`

**Version** — 0.1.0

**Status** — Partially implemented. The material profile checks run. AF03 exports a deterministic, embedded base color atlas from the authored palette and seed.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Template authors, the validator and the client renderer.

## Objective and scope

Define the few material and texture forms an asset may use, so that the
same file renders the same on Linux, Windows and desktop web at low cost.
The look is in ART-001 and budgets in ART-010.

## Inputs and outputs

Input is a template's procedural material and a recipe's `appearance`.
Output is core glTF metallic-roughness materials with at most one embedded
base color texture each.

## Data format

| Element | v1 rule |
| --- | --- |
| Shading model | Core `pbrMetallicRoughness` only |
| Base color | Factor, optionally with one sRGB PNG texture, 512 × 512 or 1024 × 1024 |
| Metallic and roughness | Scalar factors, with metallic at 0 for organic surfaces |
| Normal, occlusion and emissive textures | Not used |
| Alpha | `OPAQUE` or `MASK` |
| Faces | Single-sided |
| Vertex color | Optional `COLOR_0` |
| Extensions | None |

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-009-I01` | Procedural materials and patterns are evaluated and baked offline. The game evaluates no procedural shader graph and runs no Blender or Python. |
| `ART-009-I02` | A file uses only the forms in the table above. Any glTF extension is rejected. |
| `ART-009-I03` | Materials are single-sided and never use alpha blending. |
| `ART-009-I04` | Textures are embedded PNG with power-of-two sides up to 1024. |
| `ART-009-I05` | A bake is deterministic for a recipe and seed, and provenance records the baker. |
| `ART-009-I06` | Compressed textures, mesh compression and shared external textures are adopted only after the pinned engine and all three targets are shown to load them with the same result (C022). |

## Limits and open decisions

Budgets of one or two body materials are in ART-010.

- Whether patterns are painted in UV space by a script or baked by a
  renderer is an AF03 decision. Both run headless.
- A shared palette texture across assets would cut memory but needs
  external image support, an AF08 question.
- Normal maps may be added by a contract revision with a budget review.
- Lighting baked into base color is not allowed beyond what ART-001
  approves.

## Compatibility

Adding an allowed form is a contract version change and a new registry
`schema_version` only when the entry format changes. Existing assets stay
valid.

## Errors

`glb.extension`, `glb.external_uri`, `materials.texture_format`,
`materials.texture_size` and `materials.profile` reject the build.

## Acceptance and required tests

Implemented: an injected extension and an external buffer are rejected,
and the fixtures export one single-sided opaque material each. AF03 bakes the seeded pattern into an embedded 512 × 512 PNG and validates
the exported file. Color fidelity measurements remain pending.

## Implementation paths

[`validators/glb.py`](../../../tools/assets/validators/glb.py) and
[`exporters/gltf.py`](../../../tools/assets/exporters/gltf.py). Bakers will
live under `tools/assets/materials/` and `tools/assets/textures/`.

## Evidence and limitations

[AF02 evidence](../evidence/AF02-FACTORY.md). Both fixtures use flat
factors with no texture. The texture checks are implemented but have met
no real texture. The client build leaves out the engine's tonemapping
lookup tables and KTX2 support, and the Asset Lab uses a linear tonemapper
with provisional lights, so no color fidelity claim exists.
