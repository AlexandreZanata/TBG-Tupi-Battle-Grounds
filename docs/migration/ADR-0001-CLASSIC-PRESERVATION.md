# ADR-0001 — Classic baseline and preservation

**Status** — Accepted for P00 on 2026-11-30.

Use the verified GitHub `main` tip `51daeee6b887759e6143a556703deed6939244b7` as the Classic baseline. It includes the current Classic source, its separate MOBA workspace and the historical archive, and is tagged by an existing published backend release. The original checkout at `a3ef8a82997dd6e23e6f8bd95890d76488e3be27` tracks an older cached `origin/main` and contains local work. Pinning that checkout would omit later Classic work. Pinning the most recent desktop prerelease would omit the subsequent server fixes. The execution worktree branches from the public source without absorbing unrelated edits.

Use the existing exact-SHA backend tag as remote source preservation and add an annotated local `pre-origins-20261130-51daeee6` tag for migration tooling and discovery. The preservation prefix triggers the broad CI tag filter and the original worktree forbids pushes. The existing release ref satisfies the P00 remote source gate without a new remote ref. Freshly recheck that ref at P01 entry. Package promotion and current host activation are separate states.

Preserve TBG Arena 5v5 with its Classic sibling paths and keep `archive/` at its existing read-only location under current instructions. P01 may adapt the root-relative automation and guidance needed by the moved workspaces. A different archive disposition requires the owner to resolve the read-only rule explicitly. See the [movement map](INVENTORY.md) and [release audit](RELEASE-RISK.md).
