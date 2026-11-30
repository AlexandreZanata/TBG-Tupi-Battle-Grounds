# TBG Classic preservation inventory

**Source** — GitHub `main` at `51daeee6b887759e6143a556703deed6939244b7`. The annotated local tag is `pre-origins-20261130-51daeee6`. The existing GitHub tag `server-51daeee6b887759e6143a556703deed6939244b7` resolves to the same commit. See the [phase report](P00-REPORT.md) and [evidence](../docs/evidence/P00-CLASSIC-PRESERVATION.md).

[PRESERVATION-MANIFEST.tsv](PRESERVATION-MANIFEST.tsv) lists all 4,026 tracked paths in the source tree. Each row includes the source SHA, Git object ID, raw SHA-256, byte size, Git mode, source and planned destination paths, link target or external payload where applicable, licensing scope, and disposition. Content digests cover raw Git blob bytes without checkout transforms. The digest for the TSV itself is `0a0d3818adcffe0a75f572412f5b7176ceb631b83f261fb967d8fff62ba9c488`.

## P01 movement map

| Source group | Paths | Planned handling |
| --- | ---: | --- |
| `crates/` | 1,603 | Move together to `legacy/tbg-classic/crates/`. Preserve the 1v1 server, client, core, balance lab, updater, bundled assets, languages, and build scripts. |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | 3 | Move with Classic and keep its toolchain and dependency graph. Any new root workspace is separate. |
| `AGENTS.md`, `README.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md` | 4 | Preserve Classic copies, including scoped instructions and entry points. Keep the same applicable license and notices in the new root. |
| `docs/` | 1,192 | Preserve Classic rules, reports, media, release/operations guides, and the `docs/moba/` canon. The new P00 evidence is identified separately and was created after the baseline. |
| `web/`, `platform/` | 155 | Preserve Classic landing/admin assets, web tooling, and Android configuration, including checks and revision files. Android is outside the Origins foundation. |
| `deploy/`, `scripts/` | 314 | Preserve packaging, install, backup, host and release scripts. Rewire required CI entry points before any Classic path moves on a publishable branch. |
| `art/` | 34 | Preserve authoring inputs and generated asset lineage. Maintain attribution and third-party notices even if nothing is reused. |
| `moba/` | 109 | Move alongside the Classic `crates/` directory under `legacy/tbg-classic/`. Preserve the separate workspace, lockfile and `docs/moba/`. Code references Classic core, art, VFX and assets by relative paths. Keep the two trees adjacent. |
| `archive/` | 601 | Retain the historical pre-2.0 tree at its existing path under the current read-only rule. Keep its own notices and `archive/ARCHIVE-MANIFEST.md`. Relocation would require a separate owner decision. |
| `.github/`, `.gitattributes`, `.gitignore` | 11 | Retain active workflows as root-visible files. Preserve the original versions via the snapshot, then scope profiles, path filters, binary attributes, ignore patterns and references in P01. |

Keep source moves separate from Classic path repairs. Before removing a root path, trace its consumers in Cargo features/manifests, `build.rs`, `#[path]`, `include_str!`, `include_bytes!`, staged installer files, web asset paths, workflow `uses:` and `working-directory`, Rust toolchain discovery, script root discovery, and release-family relevance checks. For Classic, enter its own project directory before invoking Cargo. Ensure the new Origins workspace has explicit members and excludes the Classic and MOBA trees.

## Sources outside the Git tree

- The tracked Classic assets include `.tbgmesh`, `.tbgd`, fonts, imagery, and audio. The exact audited tree contains zero Git LFS pointers, submodules, and symlinks. P00 did not audit the full Git history for missing external objects or recover stripped MB-Lab/Mixamo files. The upstream historical manifest lists those exceptions and their original terms.
- Registry dependencies are external. The root and MOBA lockfiles are format 4 with 714 and 613 package records respectively, and zero `git+` dependency entries in either. Record toolchain, registry and platform dependencies when rebuilding.
- Official native, Android, backend, browser and static binaries live in release assets. Inventory and retrieval scope are in [RECOVERY.md](RECOVERY.md). Production database, backup files, private credentials, and service configuration are outside the Git preservation scope.
- Build outputs under `target/` and `dist/`, local scratch under `.local/`, secret env overrides, private SQLite data, editor/tool scratch, and caches are transient or local. The original checkout has local changes recorded in the [phase report](P00-REPORT.md). Keep those edits in their existing worktree unless the owner selects them for later integration.
