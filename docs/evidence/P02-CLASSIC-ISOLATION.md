# P02 — Classic isolation evidence

## Integrated workflow and Git checks

- `actionlint -shellcheck= .github/workflows/*.yml` passed for all seven
  definitions. A YAML path and permission audit resolved all declared
  checkout-relative working directories and reusable workflow targets,
  found 11 Classic or MOBA Cargo cache mappings backed by their lockfiles,
  and confirmed seven release/dispatch write jobs require the opt-in.
- The workflow/job identities match P01. `ci / check` still needs the six
  same lanes and always evaluates their results. The required-check tests
  reject failure, cancellation, missing, and skipped lane evidence and
  guard the explicit production opt-in (C025-I03 and C025-I05).
- `git diff --check 900131c0f33b4142fc1a94fefa539f18c2e01355 HEAD`
  passed on the integrated implementation. Classic crate content and assets,
  Cargo and MOBA manifests/locks, toolchain, host policy, and the archive
  have no P02 tree delta. The P00 manifest SHA-256 and local annotated tag's
  peeled source matched their recorded values. The original checkout's
  status fingerprint matched the pre-phase fingerprint.

## Release-scope comparison

Backend was compared with the preserved backend source at
`51daeee6b887759e6143a556703deed6939244b7`. Browser, static, native and
Android were compared with the already published source at
`77e6de34c0d28ba0f25f36e04a1003b551932e9d`. A local fixture used
`classic_changes.changed_paths` and each family's production relevance
function, with the same shared config paths as the selectors. Native used
`native_changes` and `release_relevant`.

| Compared head | Backend | Browser | Static | Native | Android |
| --- | --- | --- | --- | --- | --- |
| P01 mechanical move `37febd99` | false | false | false | false | false |
| P01 complete `900131c0` | false | false | false | false | false |
| P02 implementation `7c2f4a82` | false | false | false | false | false |

Targeted fixtures exercise Classic changes, unrelated Origins changes,
shared configuration, exact relocation, ancestry failures, and old
candidate lookup despite intervening unrelated release entries. These
are local decisions against versioned fixtures and actual Git trees.
They are separate from hosted package builds and publication receipts.

## Focused local commands

Run the Python and Node commands below from `legacy/tbg-classic/`. The
affected release/CI checks were split by area and reused at integration.
`PYTHONDONTWRITEBYTECODE=1` was set for Python validation.

| Command | Observed result |
| --- | --- |
| `python3 scripts/test-ci-required-checks.py` | 12 tests passed after adding the cross-workflow release opt-in assertion. |
| `python3 scripts/test-ci-test-lanes.py` and `python3 scripts/ci-test-lanes.py` | 17 tests passed, with the expected feature-unified required workspace and balance scopes. |
| `python3 scripts/test-patch-notes.py` | 6 tests passed, including equal source before/after relocation and detection of a real edit. |
| `python3 scripts/check-patch-notes.py --base pre-origins-20261130-51daeee6` and `python3 scripts/check-patch-notes.py --base 900131c0f33b4142fc1a94fefa539f18c2e01355` | Both validated 13 notes and ruleset `17 / 3df52af730a4e914`. |
| `python3 scripts/test-auto-deploy.py ReleaseScope DeploymentGuards.test_frontend_only_merges_do_not_redeploy_backend DeploymentGuards.test_workflow_only_builds_successful_current_main_pushes` | 9 targeted backend scope and workflow tests passed. |
| `python3 scripts/test-web-deploy.py BrowserRelease.test_source_scope_excludes_deferred_frontends_and_keeps_game_dependencies BrowserRelease.test_pipeline_retains_ci_source_gates_and_no_origin_credential` | 2 targeted browser scope and workflow tests passed. |
| `python3 scripts/test-static-deploy.py StaticRelease.test_static_scope_ignores_server_only_and_mobile_changes StaticRelease.test_static_verifier_is_bound_to_static_workflow_and_same_main_source` | 2 targeted static scope and workflow tests passed. |
| `python3 scripts/test-native-release-policy.py`, `python3 scripts/test-native-package.py`, `python3 scripts/test-native-inputs.py` | 15, 7 and 3 tests passed, respectively. |
| `python3 scripts/test-android-release.py` and `python3 scripts/test-android-package.py` | 9 release-policy and 6 package tests passed. |
| `python3 scripts/check-native-inputs.py` and `python3 scripts/check-native-version.py --base 51daeee6b887759e6143a556703deed6939244b7` | Canonical input check passed. The version check reported no shipped Classic desktop input changes. |
| `python3 scripts/test-native-artifacts.py`, `python3 scripts/test-native-catalog.py`, `python3 scripts/test-publish-native-channel.py` and `node scripts/test-native-downloads.cjs` | 4, 7 and 2 Python tests passed, plus the Node download rules. |

The locked offline server/core check failed during dependency resolution
(`postcard` not present in the local crates.io index). A local socket
preflight failed with errno 1, and neither debug binary was present.
[The report](../phases/P02-REPORT.md) contains the exact deferred command
and runtime/hosted prerequisites.
