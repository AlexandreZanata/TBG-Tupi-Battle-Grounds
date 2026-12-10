# ADR-0075 — Public promotion of the existing Origins 0.9.6.1 tag

**Status** — Owner approved the public promotion on 2026-12-10.

## Context

The published tag `origins-v0.9.6.1` already pinned the desktop packages to
`147a2cb1dfddc55f669a34df3125f3e9a2c6f343`, the reviewed integration of PR #205.
The default version announcement still pointed to 0.9.6. The public-world
catalog changed between the two versions. Stable desktop clients select the
highest non-prerelease version directly from the GitHub release list.

## Decision

Use the existing dedicated installer for this one release. Keep the tag and
desktop package bytes at the reviewed commit. The owner authorized the public
authority deployment needed to release 0.9.6.1 as stable. Verify main CI and the
release build at that commit, add the dedicated bundle from that build, and
apply the standard package checksum and intake checks before installation.
The normal first-parent version announcement applies to subsequent releases.

Under C025-I06 and C025-I07, rehearse the catalog rebind on an isolated database
restored on the VPS. Use the normal incompatible-catalog rollout controller,
which waits for existing players, seals admissions and verifies a backup
before the database transaction. Preserve the existing edge implementation
and admission policy. Under C018-I07 and C025-I08, verify the live candidate
without replacing current data with an older backup.

Confirm the active release identity, edge, account adapter and candidate game
catalog using the existing readiness probe. Publish the ready receipt, promote
the GitHub release to stable and Latest, then switch the public download
manifest to the verified release through the existing landing publisher.

[Main CI](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/actions/runs/48588040325)
· [Release build](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/actions/runs/48588099700)
· [Release](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/origins-v0.9.6.1)
