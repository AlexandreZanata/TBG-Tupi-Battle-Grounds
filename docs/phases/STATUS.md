# TBG Origins phase status

**Execution branch** — `phase/origins-foundation`

**Preservation base** — `51daeee6b887759e6143a556703deed6939244b7`

**Local preservation tag** — `pre-origins-20261130-51daeee6`

**Existing remote source ref** — `server-51daeee6b887759e6143a556703deed6939244b7`

| Phase | Status | Predecessor and evidence | Next gate |
| --- | --- | --- | --- |
| P00 Audit and preservation | Implemented | Source and remote custody verified. [Report](../migration/P00-REPORT.md) | Complete. |
| P01 Classic relocation | Implemented | P00 custody rechecked. Classic and MOBA workspaces relocated, manifest reconciled and static checks passed. [Report](P01-REPORT.md) | Retain local-only status. Queue the focused build and smoke, and carry the CI/release path work to P02. |
| P02 Origins contracts and workspace | Ready | P01 structural exit met. [C027](../migration/C027-legacy-preservation.md) is partially implemented. | Await the owner's phase instruction. Use P01's documented automation blockers before any publication work. |

P01 commits include `37febd995023ca85ef8fbb18bc10e193d1ec07fe` for the
mechanical move and `20f88ba67942b05e0939dc4aab88ebb00c663c6c` for path
repairs. See the [P01 report](P01-REPORT.md) for validation commands and
deferrals. The Origins workspace and runtime are scheduled for later phases.
