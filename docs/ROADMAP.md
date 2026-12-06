# TBG Origins roadmap

Use [phase status](phases/STATUS.md) for the recorded branch, evidence and
current handoff. The phase executor delivers the authorized scope, a reviewer
checks invariants and evidence, and the owner decides product scope, production
enablement and changes to release protection. The ownership roles below are
responsibilities for each phase.

| Phase | Work and lead responsibility | Prerequisites | Exit gate | State |
| --- | --- | --- | --- | --- |
| P00 | Audit, baseline and preservation · migration | Existing repository and source evidence | Manifest and recoverable exact source ref | Implemented |
| P01 | Relocate Classic · migration | P00 custody gate | Classic and MOBA workspaces reconciled to the manifest | Implemented, runtime check deferred |
| P02 | Classic isolation, CI and release protection · delivery | P01 tree and workspace checks | Local scope, preserved required checks, protected publishers | Implemented, required Classic CI passed in PR #86 |
| P03 | Game design, architecture and fundamental contracts · design and architecture | P00–P02 documented | Nine contracts, 28 indexed domains and a consistent stack, governance and platform baseline | Implemented as documentation |
| P04 | Network, security and operational contracts · networking and operations | P03 contracts and architecture | Eight contracts specifying bounded transport, sessions, sync and operations | Implemented as documentation |
| P05 | Gameplay, persistence, economy and future domain contracts · world and persistence design | P03–P04 contracts | All 28 contracts traceable, with failure paths and implementable P06–P13 specs | Implemented as documentation |
| [P06](phases/P06-RUST-FOUNDATION.md) | Pure Rust foundation, protocol and content · simulation and protocol | P05 catalog complete, Classic isolated | Scoped core/protocol checks, contract fixtures and loadable minimum region content | Implemented, scoped checks passed |
| [P07](phases/P07-SERVER-AND-PERSISTENCE.md) | Authoritative server, PostgreSQL, credentials and WebSocket · server and persistence | P06 plus isolated PostgreSQL | Real migrations, handshake, durable character and bounded authoritative command/snapshot path | Implemented, scoped real database and transport checks passed |
| [P08](phases/P08-MULTIPLAYER-AND-AOI.md) | Two-client movement, AOI and synchronization · network and client | P06 grid/movement and P07 real server/session | Two clients see authoritative movement and AOI transitions, with separate headless and visual evidence | Implemented, scoped checks passed |
| [P09](phases/P09-REGIONS-AND-RECOVERY.md) | Region transfer and recovery · world and persistence | P07–P08 session, movement, replication and persistence evidence | Single-owner transfer, stale checkpoint rejection and restart recovery | Implemented, real scoped checks passed |
| [P10](phases/P10-COMBAT-AND-REWARD.md) | Mounted PvE and durable reward · gameplay and economy | P09 world, real session, transfer and PostgreSQL | Creature encounter, valid targeted attack and idempotent durable reward | Implemented, real scoped checks passed |
| [P11](phases/P11-CLIENT-AND-DESKTOP-PLATFORMS.md) | 3D client and desktop paths · client and presentation | P07–P10 vertical slice | Complete loop through the UI with separate Linux, Windows and web results | Implemented, Linux and Chrome routes passed |
| [P12](phases/P12-LOAD-AND-OBSERVABILITY.md) | Bots, budgets and scoped Origins CI · capacity and delivery | Complete slice and critical correctness evidence | Real-wire load tool, scoped CI and one short local run or an exact deferral | Implemented, eight-bot local evidence |
| [P13](phases/P13-CONSOLIDATION.md) | Integrate and review the Technical Preview · integration and reviewer | P00–P12 reports and evidence | A reviewable executable slice with complete contracts and known gaps, with preservation intact | Consolidated for review, Technical Preview partial |

The minimum slice is specified by [product scope](contracts/C001-product-and-scope.md).
Six regions, three species, unrestricted PvP, territories, trade, clans, events,
authoring tools, public accounts, broader distribution and mobile have separate
future gates. Larger load scenarios require explicit authorization and evidence.

## Raptor gameplay prototype

[Raptor Gameplay Prototype 01](phases/RAPTOR-PROTOTYPE-01-REPORT.md) adds
a local training scene for the existing forest raptor, three camera
presets and the first three clips from the Asset Factory pilot. Its
offline practice state is independent of the multiplayer preview.

## Stylized Realism track

The complementary track SR00 to SR11 raises the art direction to
*Stylized Realism* and prepares rendering and crowds for growth, under
[ADR-0022](decisions/ADR-0022-stylized-realism.md). Each SR phase refines
a module that P or AF already owns. Details and states are in the
[SR roadmap](sr/ROADMAP.md) and [SR status](sr/STATUS.md). The first
delivery covers SR00 to SR05: the sculpted pilot raptor with three art
proposals, refined clips, the revised camera and the modular Ancestral
Forest. New species wait for the owner's choice of proposal (SR11).

## Performance track

[PERF00–PERF13](perf/ROADMAP.md) carries the owner goal of 120 FPS
average, stable, without lowering texture quality, plus the server
targets of C024. Measured: [PERF00–PERF02](perf/evidence/PERF00-PERF02.md).

## Procedural Audio Factory track

[BIO00–BIO20](audio/ROADMAP.md) replaces legacy production tooling in
stages under [ADR-0043](decisions/ADR-0043-procedural-audio-pilot.md).
The [initial pilot](audio/evidence/BIO00-BIO06.md) produces and verifies
candidate files offline. Owner listening approval opens the catalogue migration.

## Living Identity track

Players shape their explorer once, before the first world entry, under
[ADR-0047](decisions/ADR-0047-living-identity.md): one parametric human
family, a 48-byte recipe stored and replicated by the server, and the
[character creator](gameplay/CHARACTER-CREATOR.md) in onboarding.

| Stage | Work | State |
| --- | --- | --- |
| 1 | Character creator, parametric body and face, skin, hair and markings, legacy one-time customization, replication | Implemented and validated on Linux ([evidence](evidence/ORIGINS-LIVING-IDENTITY.md)); owner look sign-off and Windows pending |
| [2](phases/LIVING-IDENTITY-02-EQUIPMENT.md) | Human equipment, armour sets, crafting chain, equipment UI ([ADR-0056](decisions/ADR-0056-human-equipment.md), [guide](economy/HUMAN-EQUIPMENT.md)) | In progress: protocol, server, persistence and client implemented; wear modules in sibling asset PR; captures, benchmarks and Windows pending; not deployed |

## Living Skies track

[CLM00–CLM11](climate/ROADMAP.md) adds persistent world time, regional weather
and shared desktop presentation under [ADR-0053](decisions/ADR-0053-living-skies.md).
The [status report](climate/STATUS.md) records the authority and presentation gates.

[Lunar Frontier LUN00–LUN12](climate/LUNAR-FRONTIER.md) extends the same clock
and climate with a persistent lunar calendar, celestial rendering, civic fire
and the expedition equipment track. [ADR-0054](decisions/ADR-0054-lunar-frontier.md)

## Asset Factory track

The complementary track AF00 to AF11 produces and validates the visual
assets of Origins under [ADR-0015](decisions/ADR-0015-asset-factory.md). It
never blocks P07 to P13, which use flagged placeholders while art is
pending. Details, gates and parallel fronts are in the
[asset roadmap](assets/ROADMAP.md), the handoff in
[asset status](assets/STATUS.md) and the rules in the
[asset contracts](assets/CONTRACTS.md).

| Phase | Work | Prerequisites | State |
| --- | --- | --- | --- |
| [AF00](assets/phases/AF00-ASSET-CONTRACTS.md) | Universal asset contracts | P03 contracts | Implemented as documentation |
| [AF01](assets/phases/AF01-ASSET-REGISTRY.md) | Asset registry in the Bevy client | AF00, client crate, AF02 fixtures | Implemented on native Linux at fixture scope |
| [AF02](assets/phases/AF02-CLI-AND-HEADLESS-BLENDER.md) | CLI and headless Blender | AF00 | Implemented at fixture scope |
| [AF03](assets/phases/AF03-THEROPOD-GENERATOR.md) | Parametric theropod generator | AF02 | Implemented, structural checks passed |
| [AF04](assets/phases/AF04-RIGGING-AND-WEIGHTS.md) | Rigging and automatic weights | AF03 | Partial, forest pilot Game Rig |
| [AF05](assets/phases/AF05-ANIMATION-LIBRARY.md) | Theropod animation library | AF04, AF01 | Partial, forest pilot Idle, Walk and Attack |
| [AF06](assets/phases/AF06-HUMANOID-GENERATOR.md) | Humanoid generator | AF05 | Planned |
| [AF07](assets/phases/AF07-SOCKETS-MOUNTS-EQUIPMENT.md) | Sockets, mounts and equipment | AF05, AF06, AF01 | Planned |
| [AF08](assets/phases/AF08-LODS-AND-OPTIMIZATION.md) | LODs and optimization | AF05, AF01 | Planned |
| [AF09](assets/phases/AF09-ASSET-LAB.md) | Asset Lab | AF01 | Static model inspection verified on Linux |
| [AF10](assets/phases/AF10-VALIDATION-AND-CI.md) | Automated validation and CI | AF02 | Partially implemented |
| [AF11](assets/phases/AF11-ANATOMICAL-FAMILIES.md) | More anatomical families | AF03 to AF08 | Planned |

The client crate entered with AF01 ahead of P08, which now extends it.
CI validates Origins only under [ADR-0014](decisions/ADR-0014-origins-only-ci.md).
