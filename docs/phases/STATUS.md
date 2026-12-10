# TBG Origins phase status

**Execution branch** — `phase/origins-game-base`

**Foundation integration** — [PR #86](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/pull/86)
merged P00–P06 at `393bc5fc18875cfb370292b6057b4af13a993ee6`.

**Preservation base** — `51daeee6b887759e6143a556703deed6939244b7`

**Local preservation tag** — `pre-origins-20261130-51daeee6`

**Existing remote source ref** — `server-51daeee6b887759e6143a556703deed6939244b7`

| Phase | Status | Predecessor and evidence | Next gate |
| --- | --- | --- | --- |
| P00 Audit and preservation | Implemented | Source and remote custody verified. [Report](../migration/P00-REPORT.md) | Complete. |
| P01 Classic relocation | Implemented | P00 custody rechecked. Classic and MOBA workspaces relocated, manifest reconciled and static checks passed. [Report](P01-REPORT.md) | Complete at structural scope. |
| P02 Classic isolation and release CI | Implemented | P01 gate met. Existing workflows were adapted, and the required Classic CI gate passed on PR #86. [Report](P02-REPORT.md) | Classic runtime and release evidence remain scoped separately. Owner review is required for production enablement. |
| P03 Origins architecture | Implemented | P00–P02 documented. Nine fundamental contracts, 28 catalog entries, architecture, stack and development policy. [Report](P03-REPORT.md) | P04 may specify network and operating constraints. Runtime validation remains pending. |
| P04 Network and operations contracts | Implemented | P03 committed at `230839340e706649b17d55db182a4af913a2373c`. Eight network, security and operating contracts. [Report](P04-REPORT.md) | Keep numerical limits provisional and carry their acceptance into the implementation phases. |
| P05 Gameplay and persistence contracts | Implemented | P03 and P04 gates met. All 28 contracts exist, and P06–P13 implementation specs link to them. [Report](P05-REPORT.md) | Document review complete. Runtime and database gates remain with their respective phases. |
| P06 Rust foundation | Implemented and integrated | P05 entry `1ea000b2`. Two root crates, checked catalog, deterministic region state and bounded v1.0 codec. [Report](P06-REPORT.md) · [Evidence](../evidence/P06-FOUNDATION.md) | The focused Rust check and three contract targets passed. P00–P06 entered `main` via PR #86. |
| P07 Authoritative server and persistence | Implemented | P06 entry `cc6c1165`. Headless loopback server, isolated PostgreSQL migrations, credential admission, authoritative movement, checkpoints and drain. [Report](P07-REPORT.md) · [Evidence](../evidence/P07-AUTHORITATIVE-SERVER.md) | Scoped checks passed against real WebSocket and PostgreSQL. Complete at the P07 scoped gate. |
| P08 Multiplayer and client | Implemented | Real WebSocket and PostgreSQL 19 AOI, bounded queues, and the native Bevy reference client. [Report](P08-REPORT.md) · [Evidence](../evidence/P08-MULTIPLAYER.md) | The [review prerequisites](../evidence/P08-PREDECESSOR-REPAIRS.md) passed. P09 is ready. Record target evidence separately. |
| P09 Regional passage and recovery | Implemented | Both live passage directions, durable receipt replay, abort and restart passed. [Report](P09-REPORT.md) · [Evidence](../evidence/P09-HANDOFF.md) | Complete at the scoped passage gate. |
| P10 Mounted combat and durable reward | Implemented | One mounted strike and creature, durable player respawn, and private reward settlement with PostgreSQL 19. [Report](P10-REPORT.md) · [Evidence](../evidence/P10-COMBAT-REWARD.md) | P11 owns the complete desktop interaction loop. |
| P11 Desktop and browser client | Implemented | The graphical route passed on native Linux and Chrome, including AOI exit, passage, PvE and wallet recovery. [Report](P11-REPORT.md) · [Evidence](../evidence/P11-DESKTOP-PRESENTATION.md) | Windows, resized cases and exact visual correspondence remain pending. |
| P12 Load and observability | Implemented | Real-wire harness, bounded private metrics and an eight-bot split run from `9290c3a4`. [Report](P12-REPORT.md) · [Evidence](../evidence/P12-LOCAL-LOAD.md) | Qualify any wider workloads separately. |
| P13 Technical Preview consolidation | Implemented, preview partial | Custody reconciled, 28 contracts traced, latest WASM build and focused PostgreSQL regression recorded. [Report](P13-REPORT.md) · [Evidence](../evidence/ORIGINS-FOUNDATION-REPORT.md) | Owner review of PR #87. Windows, visual parity, approved assets and scoped runtime gaps remain open. |

P01 commits include `37febd995023ca85ef8fbb18bc10e193d1ec07fe` for the
mechanical move and `20f88ba67942b05e0939dc4aab88ebb00c663c6c` for path
repairs. See the [P01 report](P01-REPORT.md) for validation commands and
deferrals. The P13 report consolidates the separately observed targets and links each
remaining check to its acceptance boundary.

## NPC spoken dialogue

[ADR-0074](../decisions/ADR-0074-npc-spoken-dialogue.md) opens the native
NPC speech track. Chronicles supplies the current bilingual quest states.
The dialogue pipeline provides private review clips and a digest-bound
publication path. The owner designated upstream open-license evidence for
the default presets and approved all 1,760 in-game recordings for 0.9.6.1.
