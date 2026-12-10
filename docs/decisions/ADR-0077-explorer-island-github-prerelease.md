# ADR-0077 — Explorer Island GitHub prerelease

**Date** — 2026-12-10
**Status** — Owner authorized prerelease publication, validation and local installation.

The 0.9.6.2 candidate includes gameplay catalog revision 35. The public
authority currently uses the earlier catalog. Publish the native desktop
packages through the release workflow's tag-triggered draft path and expose
the verified packages as a prerelease for matched-authority testing. Tag
the test build as `origins-v0.9.6.2.1` and reserve `origins-v0.9.6.2` for the
first-parent main integration and public readiness verification.

Keep the version announcement on the release commit. The public rollout
uses the announcement on main, the dedicated deployment artifact, and a
matching live readiness receipt. This decision covers publishing the
GitHub release and does not authorize a rollout of the public authority.

[Island design](ADR-0076-continuous-island.md) ·
[Release watcher contract](../../ops/origins/RELEASE-PULL.md)
