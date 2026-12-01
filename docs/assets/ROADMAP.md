# Asset Factory roadmap

The AF track runs beside [P00 to P13](../ROADMAP.md) and never replaces
them. [ADR-0015](../decisions/ADR-0015-asset-factory.md) records why it
exists. Use [asset status](STATUS.md) for the current handoff and the
[contract index](CONTRACTS.md) for the rules.

| Phase | Work | Prerequisites | Exit gate | State |
| --- | --- | --- | --- | --- |
| [AF00](phases/AF00-ASSET-CONTRACTS.md) | Universal asset contracts | P03 contracts | 14 contracts written, indexed and compatible with the domain contracts | Implemented as documentation |
| [AF01](phases/AF01-ASSET-REGISTRY.md) | Asset registry in the Bevy client | AF00, a client crate, two assets | A compatible asset loads from a registry entry with no Rust change | Implemented on native Linux at fixture scope |
| [AF02](phases/AF02-CLI-AND-HEADLESS-BLENDER.md) | CLI and headless Blender | AF00, a Blender 4.5 LTS executable | An agent builds and validates a test asset from the terminal | Implemented at fixture scope |
| [AF03](phases/AF03-THEROPOD-GENERATOR.md) | Parametric theropod generator | AF02 | Three raptor presets from one generator with valid meshes | Implemented, structural checks passed |
| [AF04](phases/AF04-RIGGING-AND-WEIGHTS.md) | Rigging and automatic weights | AF03 | One generator rigs all three presets and deformation is reviewed | Partial, forest pilot Game Rig |
| [AF05](phases/AF05-ANIMATION-LIBRARY.md) | Theropod animation library | AF04, AF01 for playback | The raptor idles, walks, runs, attacks, reacts and dies in the client | Partial, forest pilot Idle, Walk and Attack |
| [AF06](phases/AF06-HUMANOID-GENERATOR.md) | Humanoid generator | AF05, so shared rig and clip modules are stable | An animated humanoid with two body variations | Implemented for `human_base`: 27 joints, nine clips, a second variation shares topology, UVs and joints; visual review pending ([evidence](evidence/AF06-HUMANOID.md)) |
| [AF07](phases/AF07-SOCKETS-MOUNTS-EQUIPMENT.md) | Sockets, mounts and equipment | AF05, AF06, AF01 | A rider on the raptor with saddle and weapon through movement and attack | Partial: raptor `socket_rider` and `socket_saddle`, `raptor_saddle`, mounted rider clips composed in Blender ([evidence](evidence/AF07-EQUIPMENT.md)); weapon, head item, armor, LOD swap and client composition pending |
| [AF08](phases/AF08-LODS-AND-OPTIMIZATION.md) | LODs and optimization | AF05, AF01 | LOD 0 to 2 pass structurally and visually with clips and sockets | Planned |
| [AF09](phases/AF09-ASSET-LAB.md) | Asset Lab | AF01 | Generated assets appear in the lab with no per-asset screen | Static model inspection verified on Linux |
| [AF10](phases/AF10-VALIDATION-AND-CI.md) | Automated validation and CI | AF02 | Invalid assets are rejected and single assets regenerate in isolation | Partially implemented |
| [AF11](phases/AF11-ANATOMICAL-FAMILIES.md) | More anatomical families | AF03 to AF08 proven on raptor and humanoid | A quadruped runs the same pipeline with no shared-module rewrite | Planned |

The [SR track](../sr/ROADMAP.md) refines AF03–AF05 for the pilot
(template `theropod_light_pilot_v2`), adds the forest kit templates and
plans SR07 LODs inside AF08.

## How the tracks meet

- AF00 depends on the P03 contracts and complements C014, C022 and C026.
  Its compatibility review covers C011, C012 and C013.
- P06 still owns authoritative content definitions, P08 multiplayer and
  synchronization, P10 mounts, combat and creatures on the server, and P12
  server capacity and network load.
- The client crate was created for AF01 and AF09 ahead of P08 by owner
  instruction. P08 adds synchronization to the same crate.
- P11 uses approved assets when they exist. Until then it uses assets
  flagged `placeholder` in the registry. Missing art never blocks P07 to
  P13, and P13 consolidates the multiplayer foundation even while art
  phases are open.
- AF09 and AF10 own graphical asset validation and the asset pipeline
  checks. AF11 can continue after the Technical Preview.

## Parallel work

| Front | Files | Conflicts with |
| --- | --- | --- |
| AF03 to AF08 generators | `tools/assets/`, `asset_source/`, `assets/` | Each other. Run them one at a time because they share rigging, animation and validator modules. |
| AF09 and client work | `crates/tbg-world-client/` | P08 and P11, which write the same crate. One writer at a time under C026-I05. |
| P07 server | `crates/tbg-world-server/`, `migrations/` | Asset work only through the root `Cargo.toml` and `Cargo.lock`. |

A generator front and a server front can run at the same time. Blender
builds use their own host lock and do not take the Cargo validation lock.

## Planned documents

`ASSET-CATALOG.md` is generated when real assets exist (AF03).
`PERFORMANCE-BUDGET.md` records measured budgets (AF08 and AF09).
`BLENDER-DEVELOPMENT.md` records template authoring practice (AF03).
`ART-DIRECTION.md` holds approved references once the owner signs off the
first canonical model. Until then ART-001 and ART-010 are the only sources.
