# ART-003 — Mesh and topology

**ID** — `ART-003`

**Version** — 0.1.0

**Status** — Partially implemented. Closed-shell, winding, attribute and UV-range checks run on fixtures and AF03. The first anatomical family also checks atlas overlap and a pinned topology signature. Rigged deformation awaits AF04.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Template authors, the validator, the LOD pipeline and the client.

## Objective and scope

Define what a deliverable mesh must be so that it deforms well, simplifies
predictably and renders cheaply. Budgets are in ART-010 and materials in
ART-009.

## Inputs and outputs

Input is the resolved anatomy of ART-002. Output is one or two mesh
primitives per LOD file with positions, normals, one UV set and, when
skinned, joints and weights.

## Data format

Triangles with 16-bit or 32-bit indices, `POSITION`, `NORMAL` and
`TEXCOORD_0` on every primitive, `JOINTS_0` and `WEIGHTS_0` on skinned ones,
and optional `COLOR_0`. Tangents and morph targets are not exported in v1.
Shape keys used for variation are applied before export.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-003-I01` | Each shell is a closed two-manifold with consistent outward winding and no zero-area triangle. The validator welds positions, checks that every edge is shared by exactly two faces in opposite directions and that the signed volume is positive. |
| `ART-003-I02` | Deforming body regions are built from planned quad topology lofted from anatomy, with edge loops around each joint. Overlapping primitives are not a final body. |
| `ART-003-I03` | Automatic remeshing is not the final solution for a deforming region. |
| `ART-003-I04` | Triangulation at export is deterministic, so the same recipe yields the same triangles. |
| `ART-003-I05` | UV coordinates stay within `[0, 1]`. Islands do not overlap unless the template declares a mirrored pair. |
| `ART-003-I06` | Eyes, teeth, claws and similar rigid parts may be separate shells. They share the body primitive and material unless ART-010 budgets allow another. |
| `ART-003-I07` | Presets of one family version share a topology signature, a hash over face connectivity and UV layout. |
| `ART-003-I08` | No vertex is left without weights on a skinned mesh, and none has more than four influences (ART-005). |

## Limits and open decisions

Proposed values are at least three edge loops at each major joint in LOD 0,
at most 65,535 vertices per primitive, and at least 4 pixels of padding
between UV islands at 1024 × 1024. Texel density targets wait for the first
textured asset.

## Compatibility

A topology change inside a family version breaks ART-003-I07 and needs a
new template version. LOD files of one asset may differ in topology but
keep the same skeleton and sockets (ART-010).

## Errors

`mesh.attributes`, `mesh.degenerate`, `mesh.non_manifold`, `mesh.inverted`
and `mesh.uv_range` reject the build. The AF03 atlas also has `mesh.uv_overlap` and
`mesh.topology_signature`. Automated deformation and joint-loop checks
remain pending.

## Acceptance and required tests

Implemented: the published fixtures pass, and a mirrored mesh is rejected
as inverted. AF03 uses fixed flanking loops for the knee, ankle, elbow and wrist. It checks
UV overlap and equal topology signatures across the three exported presets.

## Implementation paths

[`validators/glb.py`](../../../tools/assets/validators/glb.py) for the
checks. Topology helpers will live under `tools/assets/topology/` when the
first anatomical template needs them.

## Evidence and limitations

[AF02 evidence](../evidence/AF02-FACTORY.md). The fixtures are boxes and a
square tube with unit-quad UVs, so the checks have not met organic
geometry, seams or a real texture layout.
