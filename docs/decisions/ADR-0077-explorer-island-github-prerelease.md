# ADR-0077 — Explorer Island GitHub prerelease

**Date** — 2026-12-10
**Status** — Owner authorized the prerelease, local installation, and the public rollout after validation.

The 0.9.6.2 candidate includes gameplay catalog revision 35. The public
authority currently uses the earlier catalog. Publish the native desktop
packages through the release workflow's tag-triggered draft path and expose
the verified packages as a prerelease for matched-authority testing. The first
test tag exercised the packaging path. Use `origins-v0.9.6.2.2` for public
prerelease validation and reserve `origins-v0.9.6.2` for first-parent main
integration and public readiness verification.

Keep the version announcement on the release commit. The public rollout
uses the announcement on main, the dedicated deployment artifact, and a
matching live readiness receipt. Before merging the version announcement, verify the packaged candidate
and rehearse the catalog rebind on an isolated copy of the public backup.
The rollout controller must wait for existing players to leave, seal
admissions, and verify a fresh backup before applying the catalog change.
The standing storefront and stable update channel follow the ready receipt.

The Vinewood Field Post occupies ground already blocked by a rock formation
in revision 34. Its counter and character are on an existing walkable apron.
That placement preserves saved character positions during the rebind.

[Island design](ADR-0076-continuous-island.md) ·
[Release watcher contract](../../ops/origins/RELEASE-PULL.md)
