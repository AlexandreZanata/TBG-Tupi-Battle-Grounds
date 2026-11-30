# ART-014 — Licensing and provenance

**ID** — `ART-014`

**Version** — 0.1.0

**Status** — Partially implemented. Every published asset carries a license identifier and a provenance record. No third-party input has entered, and one owner decision is open.

**Owner** — Project owner for rights. Origins asset maintainers for records.

**Consumers** — Agents producing assets, packaging and reviewers.

## Objective and scope

Keep the origin and rights of every asset provable. It applies C014-I05
and [C027](../../contracts/C027-legacy-preservation.md) to the asset
factory.

## Inputs and outputs

Input is a recipe, the generator sources and any external material.
Output is a `provenance.json` beside each asset, and the `license` and
`provenance` fields of its registry entry.

## Data format

```json
{
  "schema_version": 1,
  "asset_id": "fixture_rig_probe",
  "author": "TBG Asset Factory (procedural, original project work)",
  "license": "LicenseRef-TBG-Visible-Attribution-1.0",
  "recipe": { "path": "asset_source/fixtures/fixture_rig_probe.json", "sha256": "<64 hex>" },
  "template": "probe_rig_v1",
  "seed": 0,
  "generator_version": "0.1.0",
  "generator_sources_sha256": "<64 hex>",
  "blender_version": "4.5.17 LTS",
  "export_settings": {},
  "third_party_inputs": []
}
```

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-014-I01` | Every published asset has a license identifier and a provenance record whose hash is in the registry. |
| `ART-014-I02` | Assets generated from project recipes and templates are original project work under the [project license](../../../LICENSE). |
| `ART-014-I03` | No model, texture, animation, name or distinctive design from another game or work enters an asset. Reference images are for study and are never traced or projected. |
| `ART-014-I04` | The factory depends on no paid or hosted generation service. Meshy, Tripo and Mixamo output is not an input. |
| `ART-014-I05` | A third-party input is allowed only after its license permits redistribution, it is listed in `third_party_inputs` with source, revision, author, license and hash, and its notice is added to [third-party notices](../../../THIRD_PARTY_NOTICES.md). |
| `ART-014-I06` | Classic and archive material is not an input. Any reuse needs its own entry in the [reuse matrix](../../migration/REUSE-MATRIX.md) first. |
| `ART-014-I07` | Caches, work directories, rejected variations and large renders stay out of Git. Recipes, templates, generators, the registry, hashes and approved assets within the ART-010 size budgets are committed. |

## Limits and open decisions

- **Owner decision needed.** Blender is distributed under the GNU GPL, and
  the Blender Foundation's published guidance says scripts that call its
  Python API follow GPL-compatible terms when they are shared, while
  files produced with Blender belong to their author. The factory scripts
  under `tools/assets/generators/`, `exporters/` and `previews/` import
  `bpy`, and this repository is public under the project license. The
  owner should decide the license of those directories before treating the
  current state as settled. See
  [Blender's license page](https://www.blender.org/about/license/). The
  exported assets are not affected by that question.
- Large final assets may later move to object storage. No paid service or
  new infrastructure is introduced here.

## Compatibility

The provenance `schema_version` changes with its fields. A record carries
no timestamp, so identical inputs produce an identical record.

## Errors

`license.missing` rejects a registry entry without a license or with a
wrong provenance path or digest. `asset.hash_mismatch` flags a record that
no longer matches its file.

## Acceptance and required tests

Implemented: both validators reject an empty license, and
`registry --check` verifies each provenance hash. Planned: a notice check
when the first third-party input is proposed.

## Implementation paths

[`factory/build.py`](../../../tools/assets/factory/build.py) writes the
record. [`factory/registry.py`](../../../tools/assets/factory/registry.py)
and
[`assets/registry.rs`](../../../crates/tbg-world-client/src/assets/registry.rs)
check the fields.

## Evidence and limitations

[AF02 evidence](../evidence/AF02-FACTORY.md). The two fixtures have empty
third-party lists. The record names the factory as author and does not
identify which agent or person wrote a template, which Git history holds.
