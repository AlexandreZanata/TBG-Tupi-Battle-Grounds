# P01 — Relocate TBG Classic

**Status** — Implemented. The structural exit gate was verified. Compilation,
gameplay smoke and hosted automation remain deferred.

## Entry and delivery

P00's manifest, annotated tag, clean execution worktree and already-published
source ref were checked before the move. The public
`server-51daeee6b887759e6143a556703deed6939244b7` tag still points to the
preservation base `51daeee6b887759e6143a556703deed6939244b7`.
The local branch remains `phase/origins-foundation`.

- `37febd995023ca85ef8fbb18bc10e193d1ec07fe` — mechanical relocation, including 3,422 exact renames.
- `20f88ba67942b05e0939dc4aab88ebb00c663c6c` — local path repairs, scope instructions, licensing copies, and the Classic local play guide.
- The documentation commit containing this report adds phase status, decisions and validation evidence.

The Classic workspace, lockfile, Rust pin, gameplay source, SQLite defaults,
assets, web, deploy tooling and docs are under `legacy/tbg-classic/`. TBG
Arena 5v5 has its own Cargo workspace and lockfile below `moba/`, adjacent
to the Classic sources it already uses. The root `archive/` is kept at its
original path and remains byte-identical under the read-only rule. P00
records now live in `docs/migration/`, with evidence in `docs/evidence/`.
[ADR-0002](../migration/ADR-0002-CLASSIC-RELOCATION.md) records the layout
and release decision. [C027](../migration/C027-legacy-preservation.md)
records the contract state.

## Validation

| Check | Observed result |
| --- | --- |
| Manifest and Git modes | All 4,026 baseline paths accounted for. 4,020 retained identical blobs and all modes matched. The six allowed changes are listed in [the evidence](../evidence/P01-CLASSIC-RELOCATION.md). |
| Workspace and compiler discovery | From each workspace, `cargo metadata --offline --locked --no-deps --format-version 1` resolved independent roots, members and target paths. `rustc --version` selected 1.99.0 from Classic. |
| Static web and Trunk files | `PYTHONDONTWRITEBYTECODE=1 python3 web/scripts/check.py` passed from Classic. All three local Trunk paths resolved. |
| Patch catalog | `python3 scripts/check-patch-notes.py --base 37febd995023ca85ef8fbb18bc10e193d1ec07fe` passed. The older base layout produced the expected explicit rejection. |
| Diff, references and config | `git diff --check`, staged diff checks, relative links, ignore rules and binary attributes passed. The original checkout retained its pre-phase status and content. |

## Deferred validation

- The relocated Classic `target/` has no existing cache, the original
  cache link has no target, and `CARGO_TARGET_DIR` is unset. Queue
  `flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 cargo check --locked -p tbg-server --bin tbg-server`
  from `legacy/tbg-classic/` when a usable cache is available.
- Practice, local online play, native Windows and desktop-browser runtime
  checks remain unverified. Use the [Classic local play instructions](../../legacy/tbg-classic/LEGACY-README.md)
  with matching builds, disposable client preferences and a fresh local
  database. The prior loopback probe was blocked in this sandbox. The
  browser game and visual parity require their own runtime evidence.

## CI and release gate for P02

The seven root workflows and their protection logic were retained as in
the preservation base. Their paths are transitional on this local branch.
P02 needs to align the following before any hosted run intended for review
or publication:

| Workflows | Required adaptation |
| --- | --- |
| `ci.yml` | Resolve relocated Classic tools and per-lane Cargo/Trunk working directories and caches. Keep the required fail-closed `check` aggregator. Address Classic patch and native-version comparisons across the old and new layouts without inventing a gameplay or package version bump. |
| `moba.yml` | Update positive and shared Classic path filters, the run directory, and cache scope for the nested MOBA workspace. |
| `backend-release.yml`, `web-release.yml`, `static-release.yml` | Rebase script and artifact input paths. Account for removed and renamed paths in release-family comparisons and protect the current Classic release namespace. Keep attestation workflow identity, source/source ancestry, contract/schema checks, and fail-closed order. |
| `native-release.yml`, `android-release.yml` | Update native/Android filtered inputs and cache, scripts, manifest comparisons, installer and attested promotion paths. Preserve source and package identity, version/signing policy, and existing protection checks. |

The Classic relocation is an isolated local change. The next instruction
can start P02 using [status](STATUS.md), with hosted publication gated on
resolving and verifying the workflow work above.
