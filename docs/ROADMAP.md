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
| [P08](phases/P08-MULTIPLAYER-AND-AOI.md) | Two-client movement, AOI and synchronization · network and client | P06 grid/movement and P07 real server/session | Two clients see authoritative movement and AOI transitions, with separate headless and visual evidence | Ready for owner instruction |
| [P09](phases/P09-REGIONS-AND-RECOVERY.md) | Region transfer and recovery · world and persistence | P07–P08 session, movement, replication and persistence evidence | Single-owner transfer, stale checkpoint rejection and restart recovery | Planned |
| [P10](phases/P10-COMBAT-AND-REWARD.md) | Mounted PvE and durable reward · gameplay and economy | P09 world, real session, transfer and PostgreSQL | Creature encounter, valid targeted attack and idempotent durable reward | Planned |
| [P11](phases/P11-CLIENT-AND-DESKTOP-PLATFORMS.md) | 3D client and desktop paths · client and presentation | P07–P10 vertical slice | Complete loop through the UI with separate Linux, Windows and web results | Planned |
| [P12](phases/P12-LOAD-AND-OBSERVABILITY.md) | Bots, budgets and scoped Origins CI · capacity and delivery | Complete slice and critical correctness evidence | Real-wire load tool, scoped CI and one short local run or an exact deferral | Planned |
| [P13](phases/P13-CONSOLIDATION.md) | Integrate and review the Technical Preview · integration and reviewer | P00–P12 reports and evidence | A reviewable executable slice with complete contracts and known gaps, with preservation intact | Planned |

The minimum slice is specified by [product scope](contracts/C001-product-and-scope.md).
Six regions, three species, unrestricted PvP, territories, trade, clans, events,
authoring tools, public accounts, broader distribution and mobile have separate
future gates. Larger load scenarios require explicit authorization and evidence.
