# Asset Factory contract index

These contracts govern every asset TBG Origins generates. They complement
[C014](../contracts/C014-content-and-assets.md),
[C022](../contracts/C022-rendering-and-presentation.md) and
[C026](../contracts/C026-validation-and-agents.md) and never restate their
rules. Where a domain contract and an asset contract meet, the domain
contract wins. States follow C026: Draft, Accepted, Partially implemented,
Implemented and Verified. Every number is proposed until measured.

| Contract | Owns | State |
| --- | --- | --- |
| [ART-001 — Art direction](contracts/ART-001-art-direction.md) | Visual language and the review checklist | Draft |
| [ART-002 — Anatomy and proportions](contracts/ART-002-anatomy-and-proportions.md) | Landmarks and parameter ranges | Draft |
| [ART-003 — Mesh and topology](contracts/ART-003-mesh-and-topology.md) | Deliverable mesh rules | Partially implemented |
| [ART-004 — Humanoid skeleton](contracts/ART-004-humanoid-skeleton.md) | `humanoid_v1` joints | Draft |
| [ART-005 — Creature skeleton families](contracts/ART-005-creature-skeleton-families.md) | Family rules and `theropod_light_v1` joints | Accepted |
| [ART-006 — Animation library](contracts/ART-006-animation-library.md) | Clips, states and playback rules | Partially implemented |
| [ART-007 — Sockets and mounting](contracts/ART-007-sockets-and-mounting.md) | Connection points and attachment | Partially implemented |
| [ART-008 — Modular equipment](contracts/ART-008-modular-equipment.md) | Rigid and skinned equipment | Draft |
| [ART-009 — Materials and textures](contracts/ART-009-materials-and-textures.md) | Allowed material and texture forms | Partially implemented |
| [ART-010 — LOD and performance](contracts/ART-010-lod-and-performance.md) | Per-asset budgets and LOD rules | Partially implemented |
| [ART-011 — GLB export](contracts/ART-011-glb-export.md) | Coordinates, file form and the registry schema | Partially implemented |
| [ART-012 — Asset validation](contracts/ART-012-asset-validation.md) | Checks, reports, publish gate and missing assets | Partially implemented |
| [ART-013 — Procedural generation](contracts/ART-013-procedural-generation.md) | Recipes, templates, the CLI and headless Blender | Partially implemented |
| [ART-014 — Licensing and provenance](contracts/ART-014-licensing-and-provenance.md) | Rights and origin records | Partially implemented |

See also the [AAA-Optimized Visual Polish Method](AAA-VISUAL-POLISH-METHOD.md)
for the reproducible sculpt-smoothing, anti-artifact baking, creature pelage,
water/terrain shading and weapon/aim-tracking workflow.

Each contract has the same sections: objective and scope, inputs and
outputs, data format, numbered invariants, limits and open decisions,
compatibility, errors, acceptance and required tests, implementation paths,
and evidence and limitations. Tests cite invariant IDs such as
`ART-011-I05`.

## Shared vocabulary

| Term | Meaning |
| --- | --- |
| Asset | One published visual unit with a stable asset ID |
| Recipe | Declarative JSON under `asset_source/` that selects a template and its parameters |
| Template | The generator of one family at one major version, such as `theropod_light_v1` |
| Family | An anatomy with one template, skeleton, clip library and socket set. Its ID is a recipe's `template` and a registry entry's `rig` |
| Control Rig and Game Rig | The authoring rig with controls, and the exported deform joints |
| Registry | `assets/registry.json`, the presentation manifest of C014 |
| Structural and visual approval | Automated checks on the file, and review of real renders |
| Placeholder | Intentional stand-in art flagged in the registry, or the client's built-in magenta block for an asset it cannot show |

## Directory ownership

| Path | Holds | Decides |
| --- | --- | --- |
| [`content/`](../../content/) | Authoritative gameplay definitions | Health, damage, speed, reach, footprint and rewards |
| [`asset_source/`](../../asset_source/) | Recipes | What to generate |
| [`tools/assets/`](../../tools/assets/) | The factory | How to generate and validate |
| [`assets/`](../../assets/) | Published files and the registry | What the client may load |
| [`crates/tbg-world-client/src/assets/`](../../crates/tbg-world-client/src/assets/) | The client registry | How assets are shown |

The server loads none of these visual files. An asset never sets a
gameplay value.

## Naming

Asset IDs, family IDs, bones, sockets and animation state keys are
lowercase snake case. Sides use `_l` and `_r`, numbered segments use `_01`.
Sockets are named `socket_<key>`. Clips are PascalCase. LOD files are
`lod0.glb` to `lod3.glb`. Fixture assets use the `fixture_` prefix.
