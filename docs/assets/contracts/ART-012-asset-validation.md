# ART-012 — Asset validation

**ID** — `ART-012`

**Version** — 0.1.0

**Status** — Partially implemented. Structural checks, reports and the publish gate run for the pipeline fixtures. UV overlap, topology signatures, LOD comparison and the visual review record are pending.

**Owner** — Origins asset pipeline maintainers. The project owner signs off the look of canonical models.

**Consumers** — Agents producing assets, the factory CLI, the client and reviewers.

## Objective and scope

Define which checks an asset must pass, how results are reported, what may
be published, and how the client treats an asset it cannot show. It
complements [C026](../../contracts/C026-validation-and-agents.md), which
owns evidence and status semantics.

## Inputs and outputs

- **Input** — A recipe, the exported files, the template's declared
  structure, the budgets in ART-010 and the registry.
- **Output** — A JSON report per asset, a publish or reject decision, and
  the `visual_review` state mirrored into the registry.

## Data format

```json
{
  "schema_version": 1,
  "asset_id": "fixture_rig_probe",
  "status": "passed",
  "generated": { "generator_version": "0.1.0", "blender_version": "4.5.17 LTS" },
  "metrics": { "lod0": { "triangles": 100, "bones": 4, "materials": 1 } },
  "checks": { "mesh": "passed", "rig": "passed", "visual_review": "pending" },
  "findings": []
}
```

Check states are `passed`, `failed`, `pending` and `not_applicable`. Every
metric is read from the exported bytes by a reader that does not import
Blender. A finding carries a stable `code`, a `message` and a correctable
`hint`.

| Check | Covers | State |
| --- | --- | --- |
| `recipe` | Schema, ID, template, bounded parameters | Implemented |
| `glb` | Container, version, single root, unique names, no external data, extensions, cameras or lights | Implemented |
| `mesh` | Indexed triangles, required attributes, closed two-manifold shells, outward winding, UV range | Implemented |
| `materials` | Embedded PNG, power-of-two size, single-sided, no alpha blend | Implemented |
| `rig` | Exact family joints, one skin, normalized weights, at most four influences | Implemented |
| `animations` | Exact clip set, joint-only targets below `root`, no scale channel, baked samplers, duration, loop continuity | Implemented |
| `sockets` | Each socket exists under its bone with unit scale | Implemented |
| `orientation` | Root identity, marker positions, declared bounds | Implemented |
| `budget` | Triangles, bones, materials, primitives and bytes | Implemented |
| `registry` | Listed size and hash, bindings, canonical encoding | Implemented |
| `license` | License identifier and provenance record | Implemented |
| UV overlap, texel density, topology signature, joint loops, LOD silhouette, foot sliding | ART-003, ART-006, ART-010 | Planned for AF03 to AF08 |
| `visual_review` | Real Blender and Asset Lab captures inspected | Planned workflow, see below |

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-012-I01` | A generator never certifies its own output. Structural metrics come from an independent reader of the exported file. |
| `ART-012-I02` | Build into a work directory, validate there, and publish only after every structural check passes. A failed build changes neither `assets/` nor the registry. |
| `ART-012-I03` | Structural approval and visual approval are separate states. A report never shows visual approval as a consequence of structural checks. |
| `ART-012-I04` | Visual approval covers exact bytes. When a published file's hash changes, its `visual_review` returns to `pending`. |
| `ART-012-I05` | Visual review uses real renders of the exported file and real client captures. Generated concept images are never evidence. The owner signs off the first artistic gate of each canonical model. |
| `ART-012-I06` | The client never substitutes one asset for another. An asset it cannot show appears as the built-in placeholder, which is unmistakable under any lighting, and a bounded diagnostic names the reason. |
| `ART-012-I07` | Quality limits apply to every asset. A defect is fixed in the recipe, the template or the contract, never waived per species. |

## Limits and open decisions

- Missing-asset policy. Packaging and CI fail on any registry finding. At
  runtime an unknown ID, a missing LOD, a failed load or a rejected
  registry shows the placeholder. Whether an asset is *required* for a
  route, so that its absence blocks the scene under C014 and C022, is a
  P11 decision. The Asset Lab always shows the placeholder.
- The Khronos validator is not a dependency yet. AF10 decides whether to
  pin it.
- The visual review record, with reviewer and capture paths, is defined
  when AF03 produces the first canonical model.

## Compatibility

`schema_version` identifies the report format. Reports are generated
output under `.local/asset-factory/reports/` and are not committed. Evidence
quotes them with the asset hash they describe.

## Errors

Finding codes use the check name as prefix, for example `mesh.non_manifold`,
`mesh.inverted`, `rig.bones`, `rig.weights`, `animations.channel`,
`sockets.missing`, `orientation.marker`, `budget.exceeded` and
`glb.external_uri`. `build` exits 1 on any finding, with nothing published.
Exit codes are listed in ART-013.

## Acceptance and required tests

Each implemented check has a test that feeds it a defective file and
expects its code. The suite mutates the published fixtures, so the checks
are exercised against real exporter output:
`python3 -m unittest tests.test_glb` from `tools/assets`.

## Implementation paths

[`validators/glb.py`](../../../tools/assets/validators/glb.py),
[`factory/build.py`](../../../tools/assets/factory/build.py),
[`tests/test_glb.py`](../../../tools/assets/tests/test_glb.py) and the
client fallback in
[`assets/instance.rs`](../../../crates/tbg-world-client/src/assets/instance.rs).

## Evidence and limitations

[AF02 evidence](../evidence/AF02-FACTORY.md) lists the rejection cases that
ran. [AF01 and AF09 evidence](../evidence/AF01-AF09-CLIENT.md) shows the
placeholder for an unknown ID and for a rejected registry. Only two
fixtures have passed through these checks. No organic mesh, texture or
multi-LOD asset has been validated.
