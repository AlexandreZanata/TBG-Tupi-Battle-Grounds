# AF00 — Contract review evidence

## Audit

The work started from `main` at `393bc5fc`, the merge of P00 to P06, on
2026-11-30. At that commit:

| Phase | Recorded state |
| --- | --- |
| P00 to P02 | Implemented. Classic runtime and hosted release checks deferred. |
| P03 to P05 | Implemented as documentation. 28 contracts indexed. |
| P06 | Implemented. Core and protocol packages with 23 contract tests. |
| P07 | Ready for owner instruction. A separate local worktree holds uncommitted server work. |
| P08 to P13 | Planned. No client, load tool or Origins CI existed. |

No Blender executable was on `PATH`. A Blender 4.5.17 LTS archive from an
unrelated project sat in temporary storage and was used through
`TBG_BLENDER`. No Bevy 0.20.1 source was on disk, so the pinned sources and
examples were fetched before any client code was written.

## Compatibility review

| Contract | Finding | Resolution |
| --- | --- | --- |
| C014 | Requires a presentation manifest with paths, hashes, media types, definition references, license and source records | The registry of ART-011 is that manifest and carries each field. |
| C014 | Stable keys match `[a-z][a-z0-9_-]{0,63}` | Asset IDs use the snake-case subset. |
| C014 | A required asset that cannot load leaves its scene unavailable, and definitions are never silently substituted | ART-012 shows a placeholder that is never another asset and leaves the *required* decision to P11. |
| C014-I06 | Presentation edits must not change the gameplay digest | The registry holds no gameplay value and binds definitions by kind and ID only. |
| C022-I01, I02 | One asset set and exact correspondence on three targets | ART-001-I05 forbids per-target assets and ART-010-I04 makes LOD choice deterministic. |
| C022 | glTF, LOD, instancing and KTX2 need demonstrated compatibility | ADR-0013 adopts GLB with Linux evidence only. ART-009-I06 and ART-010-I06 gate the rest. |
| C022 | 150 draw submissions proposed for the reference scene | ART-010 records that mounted crowds cannot fit it and leaves the decision to the owner. |
| C007, core `Facing` | Facing 0 is +Z and 2 is +X, named north and east, worded as clockwise | ART-011 defines facing by axes and notes the wording for P08. |
| C011 | The preview character is always mounted and appearance cannot change attributes | ART-007 and ART-008 keep mounting and equipment presentation-only. |
| C012 | A strike resolves in its tick and public combat feedback awaits a wire decision | ART-006 makes clips feedback only and defers event delivery to P10 and P11. |
| C013 | A defeated creature is retired before the next projection | ART-006 leaves the presentation-only body for `Death` to P10 and P11. |
| C026 | States, evidence locations and the Cargo lock | The same states are used. ADR-0013 adds the asset status and evidence locations. Blender uses its own lock. |
| C002 | Five packages, a headless server, Classic excluded | No package was added for assets. The server loads no visual file. |
| C027 | Classic material stays separate | ART-014-I06 excludes Classic and archive inputs. |

## Checks

`git diff --check` passed. A link checker resolved every relative link in
the changed documents, every invariant ID is unique, and each contract
state is one of the C026 states. The exact command is in the
[phase report](../phases/AF00-AF09-REPORT.md).

## Limitations

This is a document review. ART-001, ART-002, ART-004 and ART-008 are Draft.
No number in the contracts is measured. The review read C011 to C014, C022,
C026, C002, C004, C007 and C027 in full and the other contracts by index.
