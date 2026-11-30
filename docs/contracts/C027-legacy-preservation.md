# C027 — Legacy preservation

**ID** — `C027`

**Version** — 0.3.0

**Status** — Partially implemented. Source custody, relocation and local release isolation have evidence. Runtime smoke and hosted release verification remain pending.

**Owner** — Project owner and migration maintainers.

**Consumers** — Migration reviewers, Classic maintainers and Origins implementers.

## Scope

Preserve the Classic 1v1 project, its adjacent MOBA workspace and the existing
pre-2.0 historical archive. Git covers repository sources and references,
with public release assets and private backups accounted for separately.

## Inputs and outputs

Input is preservation commit `51daeee6b887759e6143a556703deed6939244b7`,
the annotated local tag `pre-origins-20261130-51daeee6`, the existing remote
tag `server-51daeee6b887759e6143a556703deed6939244b7` and the [manifest](../migration/PRESERVATION-MANIFEST.tsv).
Outputs are a recoverable source, auditable relocation map, exception
record, separate runnable workspace and scoped Classic proof.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C027-I01` | Recover the exact source SHA from the annotated local tag and an existing verified stable remote reference. Confirm recoverability before any reorganization that could compromise access. |
| `C027-I02` | Map each tracked baseline path, mode, link target and blob hash to its destination. Account for every difference and separately record any external assets or releases. |
| `C027-I03` | Keep mechanical moves separate from necessary path, scoped instruction or release-isolation repairs. Preserve Classic gameplay, licenses, lockfiles and toolchain. Keep the root `archive/` read-only under the owner rule. |
| `C027-I04` | Verify any claim of an executable reference with the matching Classic server and client, isolated data, and scoped Practice/online evidence. Evidence of a preservable source or released artifact remains separate. |
| `C027-I05` | Separate workspace dependencies, runtime paths, accounts, databases and release identifiers. Keep the Classic publisher identity, guard scripts and archived workflows intact and unmodified. Classic automation runs only after an owner-recorded restore under [ADR-0014](../decisions/ADR-0014-origins-only-ci.md). The repository's required check stays fail-closed. |

## Limits and open decisions

The complete baseline and path exceptions are recorded in
[P01 evidence](../evidence/P01-CLASSIC-RELOCATION.md). Private backups, host
activation, unpublished changes and external asset availability carry only
their documented evidence. The owner decides live release activation.

## States and errors

Audit → local custody → verified remote source → reconciled relocation →
scoped delivery or runtime verification as available. Stop dependent work
on missing objects, digests, incompatible provenance or unresolved rights.
Document any unavailable executable or hosted verification.

## Concurrency and security

Preserve other worktrees and existing user changes. Apply C026 resource
rules. Keep production configuration, credentials and player data out of
migration artifacts. Require the existing gates for Classic public releases.

## Persistence and compatibility

Classic retains its original protocol, schema, SQLite runtime and compiler
configuration. Run it from `legacy/tbg-classic/` with compatible
artifacts. PostgreSQL belongs to Origins. The local tag is a Git source
reference. Published packages and private data have separate retention and
recovery procedures.

## Acceptance and evidence

[P00 evidence](../evidence/P00-CLASSIC-PRESERVATION.md) records tag and
package observations. [P01 evidence](../evidence/P01-CLASSIC-RELOCATION.md)
records the mapped files and local workspace checks.
[P02 evidence](../evidence/P02-CLASSIC-ISOLATION.md) records the protected
locally verified workflow paths. [Recovery](../migration/RECOVERY.md)
records the deferred smoke command.

## Planned implementation and evolution

Future preservation changes update the manifest and audit exceptions
before changes are staged. Reconcile C027 and C025 when touching delivery
rules. The preserved source only changes by explicit owner decision.
