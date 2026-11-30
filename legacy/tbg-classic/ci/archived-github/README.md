# Archived TBG Classic automation

The owner retired TBG Classic's continuous integration and release
automation on 2026-11-30 ([ADR-0014](../../../../docs/decisions/ADR-0014-origins-only-ci.md)).
These files are the exact workflows and Cargo profiles that lived under
`.github/` at that point. GitHub runs workflows only from `.github/workflows/`,
so nothing here executes.

| Archived file | Former path |
| --- | --- |
| `workflows/*.yml` | `.github/workflows/*.yml` |
| `cargo-ci.toml` | `.github/cargo-ci.toml` |
| `cargo-windows-release.toml` | `.github/cargo-windows-release.toml` |

The files are unmodified. Their relative paths, the `ci` workflow name that
the release workflows listen to, and the Classic guard scripts under
`legacy/tbg-classic/scripts/` all assume the former locations. Restoring
Classic automation therefore means moving every file back to its former
path in one change, restoring the Classic `ci.yml` under a name that does
not collide with the Origins workflow, and re-running the Classic guard
scripts. Publication additionally needs the owner-controlled
`TBG_CLASSIC_RELEASE_ENABLED` variable. Treat any restore as an owner
decision recorded in a new ADR.

Classic source, lockfiles, licenses and published releases are unaffected.
See [C027](../../../../docs/contracts/C027-legacy-preservation.md).
