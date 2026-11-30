# ADR-0002 — Classic layout and publication boundary

**Status** — Accepted for P01 on 2026-11-30.

Relocate the preserved 1v1 project, web, assets, supporting tools, and the
adjacent MOBA workspace to `legacy/tbg-classic/`. Moving `moba/` with
`crates/` preserves its direct Classic source and asset paths. The P00
manifest remains the source map. Keep `archive/` at its original path
under the existing read-only rule, with its original tree and licensing
notices.

Keep `.github/` visible at the Git root, with existing workflow identities
and configuration contents. P01 moves the inputs those workflows check or
package. Their path and scope adaptation needs review together with P02
so required checks, release filters and publisher provenance remain
coherent. The migration branch stays local until that work is verified.
The remote Classic branch and already published artifacts are separate
from the relocation.

The shipped sources, dependency locks, and toolchain remain byte-identical
in the relocated workspaces. Root license and notice copies keep the
applicable terms discoverable. See the [P01 report](../phases/P01-REPORT.md)
and [reconciliation](../evidence/P01-CLASSIC-RELOCATION.md) for the exact
local path repairs.
