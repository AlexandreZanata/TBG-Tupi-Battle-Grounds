# AGENTS.md — TBG Origins transition

Treat TBG Origins as the new project at the repository root. Its planned
scope is a shared, persistent 3D world with authoritative Rust multiplayer.
Start with [phase status](docs/phases/STATUS.md) and read only the needed
phase, contracts and evidence.

- Preserve [TBG Classic](legacy/tbg-classic/LEGACY-README.md) as a separate
  workspace and follow its [scoped rules](legacy/tbg-classic/AGENTS.md) there.
  Keep the pre-2.0 [historical archive](archive/ARCHIVE-MANIFEST.md) read-only.
  Keep Classic source, databases, runtime and release identities out of Origins.
- Work on the local migration branch. Never push, merge, publish releases,
  or alter production, credentials, live data, installations or branch protections
  from this migration. Preserve other worktrees and Git history.
- Keep engineering text and commits in English. Use the [local validation
  policy](legacy/tbg-classic/docs/VALIDATION.md). All Cargo or Trunk compilation
  uses the shared nonblocking host lock and at most two Cargo jobs. Run only the
  scoped validation authorized for the phase.
- Linux is the desktop visual reference. Windows and desktop web must match the
  same presentation and visible behavior. Record evidence for each platform.
  Mobile is outside the Origins foundation.
