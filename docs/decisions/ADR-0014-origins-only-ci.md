# ADR-0014 — Origins-only CI and archived Classic automation

**Status** — Accepted by owner instruction on 2026-11-30.
[ADR-0017](ADR-0017-beta-ci.md) updates the Origins lane scope during beta.

## Context

P02 kept every TBG Classic lane in the required `ci` workflow and left six
Classic release workflows in place with publication disabled by default.
Each pull request therefore compiled, linted, tested and balance-checked
Classic, and every `main` run started the Classic release workflows up to
their publication gate. The owner decided that Classic is archived and
will no longer be changed, so that work only delays Origins and spends
runner time on code that cannot change.

## Decision

- `.github/workflows/ci.yml` validates TBG Origins only. It keeps the
  workflow name `ci` and the aggregating job `check`, which is the status
  the protected `main` branch requires. The job fails unless every lane
  reports success, through `scripts/ci-required-checks.py`.
- The lanes are `quality` (formatting, canonical gameplay catalog, asset
  registry and asset factory tests, with no Rust compilation), `core`
  (`tbg-world-core` and `tbg-world-protocol` tests), `server`
  (`tbg-world-server` unit and contract tests against a disposable
  PostgreSQL 19 container started by `scripts/origins-db-fixture.sh`) and `client`
  (`tbg-world-client` check and its registry contract test). Each command
  was run locally on the integrated tree before this change.
- The seven Classic workflows and their two Cargo profiles moved, without
  edits, to `legacy/tbg-classic/ci/archived-github/`. GitHub does not run
  workflows from that location. The folder's README lists the former
  paths and the restore procedure.
- Classic sources, lockfiles, licenses, guard scripts and published
  releases are untouched. No repository variable, secret, branch
  protection, deployment target or live service was changed.

## Consequences

- Classic balance, patch-note, native-version, MOBA, desktop-contract and
  WASM checks no longer run, and no Classic artifact can be built or
  published by automation. A change under `legacy/tbg-classic/` now passes
  the required check without any Classic validation, so Classic must stay
  frozen. Restoring it is an owner decision that needs a new ADR, the
  files moved back together, and the Classic guard scripts passing again.
- The last published Classic release remained the deployment baseline
  at adoption. Classic availability requires separate host evidence.
- [C027](../contracts/C027-legacy-preservation.md) invariant I05 was
  revised in the same change. Earlier evidence, including
  [P02](../phases/P02-REPORT.md), the [release risk audit](../migration/RELEASE-RISK.md)
  and the [preservation manifest](../migration/PRESERVATION-MANIFEST.tsv),
  keeps describing the former `.github/` paths as they were when recorded.
- [P12](../phases/P12-LOAD-AND-OBSERVABILITY.md) extends this workflow
  instead of introducing Origins CI. [P13](../phases/P13-CONSOLIDATION.md)
  reconciles the archived paths against this decision.
- Not included: a Blender lane for asset generation, a browser (WASM)
  check of the client, and clippy. AF10 and P11 decide those with
  evidence. Blender-dependent factory tests skip on hosted runners.

## Hosted evidence

GitHub Actions reported success for `quality`, `core`, `server` and the
aggregate `check` on pull request #87 at
`163fd3801be56bd8d0f256c557e47b5dc49bebef`. That run used the three-lane
beta scope from ADR-0017. The result applies to that exact head.
[Pull request #87](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/pull/87) · [Actions run](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/actions/runs/46468503071)
