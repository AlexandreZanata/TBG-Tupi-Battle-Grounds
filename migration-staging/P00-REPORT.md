# P00 — Audit, baseline and preservation report

**Status** — Implemented. Source preservation, manifest integrity and remote ref were verified. The local runtime checks remain deferred.

## Source and execution state

- Execution branch `phase/origins-foundation` uses the isolated worktree `/tmp/tbg-origins-foundation`. Its base is GitHub `main` at `51daeee6b887759e6143a556703deed6939244b7`. This report and its supporting files are the documentation commit immediately after the source snapshot.
- The original checkout remains on `phase/native-linux-windows` at `a3ef8a82997dd6e23e6f8bd95890d76488e3be27`, one commit ahead and 929 behind the verified GitHub source. Its `origin/main` tracking ref remains at `b480721d7e62c6eadf432f5dabff7745e35df6a7`. The tracked local changes cover `AGENTS.md`, `Cargo.lock`, `README.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md` and `docs/ROADMAP.md`. The untracked plan, local validation and visual correspondence docs, `.claude/`, `.local` and `target` also remain in that checkout.
- The annotated local tag `pre-origins-20261130-51daeee6` points to the original source. The exact SHA is already recoverable remotely through `server-51daeee6b887759e6143a556703deed6939244b7`. The P00 branch and the new annotated tag remain local. Existing GitHub package tags for desktop, web, static and Android point to `77e6de34c0d28ba0f25f36e04a1003b551932e9d`. The source diff includes backend/browser-account origin and emoji endpoint fixes, a backend test, and supporting docs after those packages. See [ADR-0001](ADR-0001-CLASSIC-PRESERVATION.md) and [GitHub and artifact evidence](../docs/evidence/P00-CLASSIC-PRESERVATION.md).
- The source compiler pin is Rust 1.99.0. Direct source and package checks identify MatchContract `w40-r17-3df52af730a4e914` and SQLite schema 12. The source has distinct root and MOBA workspaces and lockfiles. MOBA's path imports of Classic components must be preserved. The old Unity/Nakama/Python `archive/` was inventoried read-only.

## Deliverables and checks

| Check | Command or evidence | Observed result |
| --- | --- | --- |
| Exact remote refs | `git ls-remote --symref` and public GitHub release API | Confirmed the remote `main`, the exact-SHA backend tag, the desktop/browser/static/Android release tags, historical tag, and MOBA branches. |
| Tagged local recovery | `git cat-file -t refs/tags/pre-origins-20261130-51daeee6`, `git rev-parse 'refs/tags/pre-origins-20261130-51daeee6^{commit}'`, and `git archive --format=tar` over four selected files | Returned `tag`, the expected source SHA, and the original root manifest, license, MOBA manifest and toolchain from the tag. |
| Content integrity | `git ls-tree -rz --full-tree`, `git cat-file --batch`, Git object ID and SHA-256 recomputation | Verified the 4,026 manifest paths and 3,990 distinct blobs. Found zero LFS pointers, gitlinks and symlinks. See [inventory](INVENTORY.md) and [manifest](PRESERVATION-MANIFEST.tsv). |
| Artifact identity and compatibility | GitHub release API, in-memory HTTPS download and tar inspection, SHA-256 and independent ruleset hash | Exact-base backend artifact, both member checksums and the embedded source/contract/schema matched. Other package sets were checked by metadata. |
| Checkout isolation | Original `git status --porcelain=v1 -uall`, tracked diff hash, hashes of the listed untracked files and symlink target strings, compared before and after | Original branch, worktree status, diff and local file hashes match the pre-audit values. P00 adds only documentation and evidence on the execution branch. |
| Document scope | `git diff --check`, staged diff check, and local Markdown link validation | Eight Markdown files and 28 local links validated. The manifest covers the complete source tree. |
| Release scope | Ran the backend, web and static `relevant()` path predicates against the exact P00 file list | All three returned false. No workflows or release configuration changed. |

Contract [C027](C027-legacy-preservation.md) is drafted. Its exact source/ref and source-integrity evidence is available. P01 will assess the inventory mapping against the relocated paths. [Recovery and smoke commands](RECOVERY.md), [workflow risk](RELEASE-RISK.md), and the [reuse matrix](REUSE-MATRIX.md) are ready for the next phase.

## Deferred checks

| Check | Exact action | Reason |
| --- | --- | --- |
| Classic focused source compilation | `flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 cargo check --locked -p tbg-server --bin tbg-server` | The original `target` links to a missing cache, the isolated source has no target cache, and `CARGO_TARGET_DIR` is unset. The pinned compiler is installed. |
| Classic Linux Practice and online smoke | Use the loopback server and client commands in [RECOVERY.md](RECOVERY.md), play a Practice then an online match with isolated guest data | No matching local build cache. A sandbox preflight failed at socket creation with `PermissionError: [Errno 1] Operation not permitted`. Package identity verification does not exercise runtime play. |
| Live published installation and backups | Review existing host receipts and backup evidence only in a separately authorized operational task | This phase audited public release artifacts. Host activation, backup availability, and private data were outside the P00 scope. |

## P01 entry and P02 risks

P00's Git custody gate is satisfied by the existing public exact-SHA backend tag. Re-resolve the ref at P01 entry and proceed only on the owner's next instruction. Use the [movement map](INVENTORY.md), keep the historical archive at its current path under the owner rule, and preserve the MOBA sibling paths and attribution. Move the new migration records into `docs/migration/` and update their evidence links. Create `docs/phases/STATUS.md` in P01. Check post-move mode/content deltas and keep packaging and CI path adaptations in their own changes.

Before P02 adds any Origins code, verify workspace and lockfile isolation, toolchain discovery from both roots, and the absence of Classic imports in Origins. Review release-family path filters, compare-based rename detection, and CI check compatibility before introducing new root manifests or publishable paths. Preserve SQLite and existing artifact identities for Classic. Design Origins authentication, persistence and configuration with independent contracts and runtime directories. Keep all checks deferred by P00 visible until covered with new evidence.
