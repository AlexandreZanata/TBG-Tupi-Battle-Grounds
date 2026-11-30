# Classic release and publication audit

Audited all seven workflow definitions in the selected baseline at `51daeee6b887759e6143a556703deed6939244b7` and compared the old local branch's tag workflow. Sources and remote observations are recorded in the [evidence](../docs/evidence/P00-CLASSIC-PRESERVATION.md).

| Pipeline | Observed trigger and publication guard | P01 risk to preserve |
| --- | --- | --- |
| `ci.yml` | PR, main push, broad tag pushes excluding `v[0-9]*`, dispatch and workflow call. No publication job. Six lanes feed fail-closed `check`. | A new `pre-origins-*` tag triggers full hosted CI. Keep the check identity, local resource rules, and correct workspace scope. |
| `backend-release.yml` | Completed successful same-repo `ci` main **push** with exact current main SHA. Scope compares against the latest published backend candidate before packaging. | Review new and removed old paths from the compare API. Keep `server-<SHA>` namespace, provenance, schema/contract and admission/slot gates. |
| `web-release.yml`, `static-release.yml` | Same CI run-event/head/source gates. Each family compares against its last published candidate and packages separately. | Keep browser and static prefixes, manifest/checksum verification, immutable asset paths, pointer rollback and the production landing/admin boundaries. |
| `native-release.yml` | Filtered main pushes and PR validation plus manual dispatch. Main can create a version tag and dispatch validated release; direct tag publication needs tag-ref dispatch with `publish` and successful evidence. | Keep version and patch policy, toolchain/pinned tools, Linux and Windows checks, artifact promotion, updater trust and live-contract acceptance. The original older checkout has a different matching `v*-native.*` tag-push publication path. |
| `android-release.yml` | Filtered PR checks, completed same-repo main-push CI with current-source and revision scope checks, then main release and exact-byte promotion. Manual publication needs tag ref, explicit request and a verified promotion run. | Preserve Classic beta inputs, signing/revision lineage, contract, attestation and availability rules. Keep Android outside Origins implementation. |
| `moba.yml` | Filtered PR/main push and manual dispatch. Runs in `moba/` with read-only permissions and checks dependent Classic source/asset paths. | Adapt filters, directory, and cache scope after moves while keeping the workspace distinct. |

The inspected workflow set has no top-level GitHub `release:`, `create:` or scheduled publication trigger. The delivery service uses GitHub release discovery and attestations under `deploy/auto/`. The repository documents pull-based host promotion, current-source gates, minimum source ancestry, contract/schema and artifact hash checks, and protected browser/static pointer updates. Script patterns and timers are evidence of code paths. Active host configuration, applied release receipts, enabled timers, and private backup state were outside the audit.

The public GitHub branch rules endpoint returned an empty result for `main`. That endpoint alone cannot establish the repository's required status checks or any external branch protection settings. Preserve documented `check` compatibility and confirm externally configured protections before changing workflow identities. There is no evidence that production settings changed.

## Ref disposition

The local preservation tag points to the unmodified source. Its name matches the broad hosted CI tag filter. The selected Git source workflow contents show main/dispatch guards for publication, but the owner instructions for the original checkout still forbid pushes. Use the existing publicly reachable exact-SHA backend tag for remote preservation. The execution branch and new preservation tag stay local. P01 should re-resolve the existing remote tag before moving source. No PR is needed during P00.
