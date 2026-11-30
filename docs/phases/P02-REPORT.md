# P02 — Classic isolation and protected delivery

**Status** — Implemented. Local workflow and source-boundary evidence is in
[the P02 evidence](../evidence/P02-CLASSIC-ISOLATION.md). Hosted validation,
production enablement and runtime smoke remain pending.

## Entry and delivery

P01's clean head was `900131c0f33b4142fc1a94fefa539f18c2e01355` on
`phase/origins-foundation`. Commit `7c2f4a8239377678913cc4ca51a9573a01a95693`
contains the P02 workflow, comparison and regression-check changes. This
report is in the separate P02 documentation commit. The preservation tag still resolves to
`51daeee6b887759e6143a556703deed6939244b7`, and the P00 manifest kept its
verified SHA-256. P01's exact-source remote tag remains its custody evidence.

- The Classic cwd is `legacy/tbg-classic/` with its original toolchain, Cargo
  workspace, lockfile, package names, asset paths, service config and SQLite
  settings. The adjacent MOBA workspace has its own manifest, lockfile and
  cache placement. The Git root has no Origins Cargo workspace or payload.
- The seven executable workflows retain their root identities. The Classic
  renderer and required CI lanes have unchanged scope, with cache, config,
  tool and input paths resolved to the relocated tree. The fail-closed
  `ci / check` remains the aggregate for the same six Classic lanes.
- Scope checks compare the relevant Classic inputs across Git revisions
  using the layout at each revision. Backend, browser and static select
  against the latest published family candidate after checking the current
  event's scope. Native and Android preserve version and exact-source
  artifact checks. The patch-note gate compares the watched gameplay blob
  contents, keeping true changes visible across a directory move.
- Production writes require `TBG_CLASSIC_RELEASE_ENABLED=true` and their
  existing trusted source and artifact gates. Exact-source dispatch
  promotion remains tied to reviewed main. The [release risk audit](../migration/RELEASE-RISK.md)
  describes the P02 workflow behavior and external GitHub/host boundaries.

The affected contracts are [C025](../migration/C025-classic-delivery.md) and
[C027](../migration/C027-legacy-preservation.md).
[ADR-0003](../migration/ADR-0003-CLASSIC-RELEASE-BOUNDARY.md) records the
publication and candidate-scope decisions.

## Deferred

- The focused check
  `flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 cargo check --offline --locked -p tbg-server --bin tbg-server`
  returned exit 101 before compilation. The local crates.io index did not
  resolve `postcard` required by `tbg-core`. Both workspaces lacked a target
  cache. Repeat the narrowly scoped check from Classic with the normal
  registry/cache available and the same lock.
- Practice and online smoke require matching local server/client binaries,
  disposable SQLite and client data, and an available loopback socket. No
  matching debug binaries were present, and the sandbox socket probe
  returned `PermissionError: [Errno 1] Operation not permitted`. See the
  [Classic play guide](../../legacy/tbg-classic/LEGACY-README.md).
- Hosted GitHub Actions, package builds, attestation receipts, Windows and
  browser runtime checks, protected branch configuration and host acceptance
  were outside the local evidence. Existing deployed Classic artifacts and
  host controllers are independent of these local changes.

P02's local isolation exit gate has evidence. P03 may start on the owner's
next phase instruction. Keep production publication off while the hosted
and external settings prerequisites remain pending.
