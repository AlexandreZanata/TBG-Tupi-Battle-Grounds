# ADR-0004 — Origins and Classic boundary

**Status** — Accepted for P03.

Classic has an exact recoverable source, separate 1v1 and MOBA workspaces
under `legacy/tbg-classic/`, and the read-only root pre-2.0 archive.
Origins is a separate root project in the same Git repository. Its future
workspace, services, PostgreSQL data, payload names and validation do not
use Classic code, accounts, data stores, cache roots or publication identity.

The [P00 preservation decision](../migration/ADR-0001-CLASSIC-PRESERVATION.md),
[P01 relocation decision](../migration/ADR-0002-CLASSIC-RELOCATION.md) and
[P02 delivery decision](../migration/ADR-0003-CLASSIC-RELEASE-BOUNDARY.md)
retain the original source and publication evidence. [C027](../contracts/C027-legacy-preservation.md)
owns the ongoing boundary. Keep copyright attribution and existing license
terms discoverable from both projects. Review rights and compatibility for
each proposed reuse in the [reuse matrix](../migration/REUSE-MATRIX.md).
