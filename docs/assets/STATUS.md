# Asset Factory status

**Execution branch** — `phase/origins-game-base`, which continues
`phase/af00-asset-contracts` (from `main` at `393bc5fc`) and merges the P07
server branch.

**Next eligible phase** — AF04 after art review and owner instruction. Read the
[AF03 evidence](evidence/AF03-THEROPOD.md) before continuing.

| Phase | Status | Evidence | Next gate |
| --- | --- | --- | --- |
| AF00 Contracts | Implemented as documentation | [Contract review](evidence/AF00-CONTRACT-REVIEW.md) · [Report](phases/AF00-AF09-REPORT.md) | Owner review of the Draft contracts and the open decisions. |
| AF01 Asset registry | Implemented on native Linux at fixture scope | [Client evidence](evidence/AF01-AF09-CLIENT.md) | Windows and desktop web evidence, a runtime hash policy, real assets and memory measurements. |
| AF02 CLI and headless Blender | Implemented at fixture scope | [Factory evidence](evidence/AF02-FACTORY.md) | The authoring host runs Blender 4.5.17 LTS. |
| AF03 Theropod generator | Implemented, structural checks passed | [Evidence](evidence/AF03-THEROPOD.md) · [Catalog](ASSET-CATALOG.md) | Owner review of the three prototypes before rigging. |
| AF04 to AF08 | Planned | — | Follow the roadmap order. |
| AF09 Asset Lab | Static model inspection verified on native Linux | [Iteration report](phases/AF03-AF09-ITERATION-REPORT.md) · [Captures and metrics](evidence/AF03-THEROPOD.md) | Skinned wireframe, riders, GPU measurements and authorized large scenarios. |
| AF10 Validation and CI | Partially implemented | [Factory evidence](evidence/AF02-FACTORY.md) · [ADR-0014](../decisions/ADR-0014-origins-only-ci.md) | The beta quality lane checks the registry. Hosted Blender verification remains a release decision. |
| AF11 Families | Planned | — | After AF03 to AF08. |

## Open owner decisions

1. The license of the Blender-side factory scripts (ART-014).
2. Sign-off of the visual direction for the AF03 raptor (ART-001).
3. The scene draw budget of C022 against mounted crowds (ART-010).

## Known coordination points

- The P07 server branch is merged into the execution branch. The asset ADR
  became ADR-0015 because P07 had already recorded ADR-0013.
- The published registry holds three AF03 prototypes, three fixtures and two blockout
  placeholders, `placeholder_starter_mount` and
  `placeholder_forest_creature`, bound to the `starter-mount` and
  `forest-creature` definitions and flagged `placeholder: true`. The AF03 prototypes have no gameplay bindings.
  Final creature, character, equipment and environment assets remain pending.
