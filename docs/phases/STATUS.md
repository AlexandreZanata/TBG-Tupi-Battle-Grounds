# TBG Origins phase status

**Execution branch** — `phase/origins-foundation`

**Preservation base** — `51daeee6b887759e6143a556703deed6939244b7`

**Local preservation tag** — `pre-origins-20261130-51daeee6`

**Existing remote source ref** — `server-51daeee6b887759e6143a556703deed6939244b7`

| Phase | Status | Predecessor and evidence | Next gate |
| --- | --- | --- | --- |
| P00 Audit and preservation | Implemented | Source and remote custody verified. [Report](../migration/P00-REPORT.md) | Complete. |
| P01 Classic relocation | Implemented | P00 custody rechecked. Classic and MOBA workspaces relocated, manifest reconciled and static checks passed. [Report](P01-REPORT.md) | Complete at structural scope. |
| P02 Classic isolation and release CI | Implemented | P01 gate met. Existing workflows were adapted and Classic publication is disabled by default. [Report](P02-REPORT.md) | Keep hosted CI and runtime checks pending. Owner review is required for production enablement. |
| P03 Origins architecture | Ready | P02 local isolation gate met. See [C025](../migration/C025-classic-delivery.md) and [C027](../migration/C027-legacy-preservation.md). | Await the owner's instruction. Keep Origins and Classic validation and payloads independent. |

P01 commits include `37febd995023ca85ef8fbb18bc10e193d1ec07fe` for the
mechanical move and `20f88ba67942b05e0939dc4aab88ebb00c663c6c` for path
repairs. See the [P01 report](P01-REPORT.md) for validation commands and
deferrals. The Origins workspace and runtime are scheduled for later phases.
