# C027 — Legacy preservation

**Version** — 0.1.0

**State** — Partially implemented. P00 verified source recovery, P01 verified the relocated tree and workspaces, and P02 implemented the [Classic delivery boundary](C025-classic-delivery.md). The focused build, runtime smoke, and hosted release evidence remain pending.

**Scope** — Preserve the Classic 1v1 source and referenced playable generations, including TBG Arena 5v5 and the historical archive. The production database, credentials, host state, and externally licensed or missing assets are outside Git custody.

**Owner and consumers** — The project owner controls retention and publication. The phase executor and reviewer maintain the manifest and verify it. Classic maintainers and operators use the recovery instructions. Origins consumes the inventory and may use only explicitly approved, independently attributed material.

| Invariant | Observable acceptance |
| --- | --- |
| `C027-I01` Recoverable source | Resolve the annotated local preservation tag and an existing remote tag or equivalent stable ref to the recorded baseline SHA. A new worktree or fetch can recover that commit before any reorganization. |
| `C027-I02` Content integrity | Compare every baseline Git path against the manifest, including mode, link target where applicable, and hash. After movement, map each source to its destination and account for every difference. |
| `C027-I03` Limited Classic changes | Split path-only moves from subsequent repairs. Permit only necessary layout, build-path, documentation and automation-isolation differences in the preservation change. Keep gameplay contracts, compiler pin, dependency locks, and attribution. Historical `archive/` remains read-only at its current location under the current owner rule. |
| `C027-I04` Executable reference | From the preserved root, bring up the matching server and client against isolated local dependencies. Record a Practice smoke and an online loopback check with source and platform scope. Treat a recoverable source or published package as separate evidence from runtime behavior. |
| `C027-I05` Environment and release isolation | Origins cannot import Classic runtime, join its database, claim its official artifact names, or change its production installation. Preserve the existing publisher identity, contract/schema checks and required CI when adapting paths. |

**Inputs and outputs** — Source SHA, annotated tag, existing remote ref, per-path manifest, documented mapping and check commands produce a verified source state, a movement exception list, and separately scoped runtime results.

**States and failures** — Audit → preserved locally → remote recovery confirmed → eligible for relocation. Missing objects, digest or mode mismatches, missing remote ref, or unknown licensing needed for reuse stop affected steps. Keep unavailable runtime checks pending with commands, target and failure reason.

**Concurrency and compatibility** — Work in isolation from existing checkouts, leave their local edits intact, and use the repository's shared nonblocking compilation lock. Preserve the original MatchContract, SQLite schema, toolchain and terminal working directory when checking Classic. Record any release SHA different from the source.

**Evidence** — [Git ref and artifact observations](../evidence/P00-CLASSIC-PRESERVATION.md), [manifest](PRESERVATION-MANIFEST.tsv), and [recovery](RECOVERY.md). [P01 evidence](../evidence/P01-CLASSIC-RELOCATION.md) records the verified mapping. [P02](../phases/P02-REPORT.md) records local isolation and the remaining hosted and runtime checks. Carry this contract into the Origins index when that index is established.
