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
| P03 Origins architecture | Implemented | P00–P02 documented. Nine fundamental contracts, 28 catalog entries, architecture, stack and development policy. [Report](P03-REPORT.md) | P04 may specify network and operating constraints. Runtime validation remains pending. |
| P04 Network and operations contracts | Ready | P03 design gate met. See the [contract index](../contracts/INDEX.md). | Complete the wire, session, backpressure and security contracts before dependent code. |

P01 commits include `37febd995023ca85ef8fbb18bc10e193d1ec07fe` for the
mechanical move and `20f88ba67942b05e0939dc4aab88ebb00c663c6c` for path
repairs. See the [P01 report](P01-REPORT.md) for validation commands and
deferrals. The Origins workspace and runtime are scheduled for later phases.
