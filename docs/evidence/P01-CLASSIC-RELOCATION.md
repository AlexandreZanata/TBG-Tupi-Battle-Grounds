# P01 — Classic relocation evidence

## Refs and source reconciliation

The public exact-source tag was checked before moving files:

```text
51daeee6b887759e6143a556703deed6939244b7  refs/tags/server-51daeee6b887759e6143a556703deed6939244b7
```

The mechanical commit `37febd995023ca85ef8fbb18bc10e193d1ec07fe` contained
3,422 exact Git renames. The staged reconciliation of 4,035 paths matched
the complete [baseline manifest](../migration/PRESERVATION-MANIFEST.tsv)
and the nine P00 audit records, allowing their new document locations.
No staged blob or mode differed from its source. The SHA-256 of the
manifest remains
`0a0d3818adcffe0a75f572412f5b7176ceb631b83f261fb967d8fff62ba9c488`.

After the path repair commit `20f88ba67942b05e0939dc4aab88ebb00c663c6c`,
the source and destination trees read by `git ls-tree -rz --full-tree`
matched all 4,026 manifest mappings and Git modes, with no missing
destinations. Of those mappings, 4,020 blob IDs matched exactly. The
six permitted differences were:

| Destination | Change |
| --- | --- |
| `.gitignore` | Scope Classic SQLite output to the relocated project as well as the Git root. |
| `legacy/tbg-classic/AGENTS.md` | Establish Classic scope and point to the root archive and migration instructions. |
| `legacy/tbg-classic/README.md` | Point local commands and historical archive links to their actual locations. |
| `legacy/tbg-classic/THIRD_PARTY_NOTICES.md` | Repair the historical notice link. The notice text and legal terms are preserved. |
| `legacy/tbg-classic/docs/DEVELOPMENT.md` | Start commands in the Classic directory and use a relocated base for the local patch check. |
| `legacy/tbg-classic/scripts/check-patch-notes.py` | Use Classic-relative Git paths and require a post-relocation base inside that workspace. |

The mechanical diff passed `git -c diff.renameLimit=0 diff --check --find-renames=100%`
between the P00 and mechanical commits. The path repair diff passed
`git diff --check` between the mechanical and repair commits. Exact rename
detection preserves intentional whitespace in unchanged third-party licenses
and historical reports.

The root license and third-party notice copies match their original Git blobs.
The `archive/` tree stayed at `bf1e20d12e1a8de046578fd661a9544b597ea4b8`.
The `.github/` tree matched the source. All original workflow definitions
and global CI tool configs remain there. The pre-phase and post-phase
`git status --porcelain=v1 -uall` fingerprints for the original checkout
matched.

## Local checks

- `rustc --version` from the Classic directory reported `rustc 1.99.0 (b940084d7 2026-09-28)`.
- `cargo metadata --offline --locked --no-deps --format-version 1` reported five packages and its own `target/` from the Classic directory. From `moba/`, it reported three MOBA packages and a separate `moba/target/`. Both calls inspected manifests without compilation. The Git root contains no Cargo workspace manifest.
- `PYTHONDONTWRITEBYTECODE=1 python3 web/scripts/check.py` from Classic passed for the 208 landing, 16 public admin, 23 admin app and 23 admin preview file mappings. The generated catalogs were current.
- The Trunk config resolved `index.html`, the three local `data-trunk` paths and the configured `dist` output path. This was a structural check.
- `python3 scripts/check-patch-notes.py --base 37febd995023ca85ef8fbb18bc10e193d1ec07fe` returned `Patch notes OK: 13 entries; current ruleset 17 / 3df52af730a4e914`. The script explicitly rejected the pre-relocation layout.
- `git check-ignore` recognized relocated SQLite, target, dist and private env paths. `git check-attr text` confirmed historical archive bytes and packed model bytes are exempt from text conversion. A relative Markdown link comparison found no previously valid tracked local links broken by the move.

See the [P01 report](../phases/P01-REPORT.md) for the outstanding runtime
and automation work. The package digests and origins of previously released
binaries remain recorded in [P00 evidence](P00-CLASSIC-PRESERVATION.md).
