# Asset Factory status

**Execution branch** — `phase/origins-game-base`, which continues
`phase/af00-asset-contracts` (from `main` at `393bc5fc`) and merges the P07
server branch.

**Next eligible phase** — AF03, on owner instruction. Read this file and
the last commit, then continue without restarting earlier phases.

| Phase | Status | Evidence | Next gate |
| --- | --- | --- | --- |
| AF00 Contracts | Implemented as documentation | [Contract review](evidence/AF00-CONTRACT-REVIEW.md) · [Report](phases/AF00-AF09-REPORT.md) | Owner review of the Draft contracts and the open decisions. |
| AF01 Asset registry | Implemented on native Linux at fixture scope | [Client evidence](evidence/AF01-AF09-CLIENT.md) | Windows and desktop web evidence, a runtime hash policy, real assets and memory measurements. |
| AF02 CLI and headless Blender | Implemented at fixture scope | [Factory evidence](evidence/AF02-FACTORY.md) | A permanent Blender 4.5 LTS installation on the authoring host. |
| AF03 Theropod generator | Ready for owner instruction | — | First organic template. |
| AF04 to AF08 | Planned | — | Follow the roadmap order. |
| AF09 Asset Lab | Base implemented on native Linux | [Client evidence](evidence/AF01-AF09-CLIENT.md) | Riders, wireframe, renderer counters, memory, load time and authorized large scenarios. |
| AF10 Validation and CI | Partially implemented | [Factory evidence](evidence/AF02-FACTORY.md) · [ADR-0014](../decisions/ADR-0014-origins-only-ci.md) | First hosted run of the Origins workflow, then a decision on a Blender lane. |
| AF11 Families | Planned | — | After AF03 to AF08. |

## Open owner decisions

1. The license of the Blender-side factory scripts (ART-014).
2. A permanent Blender 4.5 LTS installation. The evidence host used a
   temporary copy, and without one `doctor` exits with code 3.
3. Sign-off of the art direction once AF03 produces a raptor (ART-001).
4. The scene draw budget of C022 against mounted crowds (ART-010).

## Known coordination points

- The P07 server branch is merged into the execution branch. The asset ADR
  became ADR-0015 because P07 had already recorded ADR-0013.
- The published registry holds three fixtures and two blockout
  placeholders, `placeholder_starter_mount` and
  `placeholder_forest_creature`, bound to the `starter-mount` and
  `forest-creature` definitions and flagged `placeholder: true`. No final
  creature, character, equipment or environment asset exists.
