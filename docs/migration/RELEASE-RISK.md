# Classic release and publication audit

## P13 review state

The P13 integration tree contains one executable workflow at
`.github/workflows/ci.yml`. Its `quality`, `core`, and `server` lanes
validate Origins and feed the required fail-closed `check` job. The former
Classic workflows and Cargo profiles are preserved under
`legacy/tbg-classic/ci/archived-github/`.
[Classic archive decision](../decisions/ADR-0014-origins-only-ci.md) ·
[Beta CI policy](../decisions/ADR-0017-beta-ci.md)

The inspected GitHub `main` revision `393bc5fc` retains the P02 workflow
paths. Their publication routes require eligible same-repository `main`
pushes or explicitly dispatched promotion of reviewed artifacts, with
Classic publication enabled by the owner. The sections below record the
historical P00 and P02 controls.
[P13 custody and review evidence](../evidence/ORIGINS-FOUNDATION-REPORT.md)

The [P00 audit](../evidence/P00-CLASSIC-PRESERVATION.md) records the seven
workflows at the preserved source `51daeee6b887759e6143a556703deed6939244b7`.
P02 updates those same executable workflow files under `.github/workflows/`.
The existing Classic source tag remains the remote preservation reference.
See [C025](C025-classic-delivery.md) and [ADR-0003](ADR-0003-CLASSIC-RELEASE-BOUNDARY.md).

## Workflow and package scope

| Workflow | Scope and publication boundary |
| --- | --- |
| `ci.yml` | The required `ci / check` still aggregates `quality`, `clippy`, `test`, `balance`, `wasm`, and `desktop-ui` fail-closed. Those jobs use Classic paths and caches on PR, main, existing validation-tag, and explicit validation triggers. They provide Classic evidence only. |
| `moba.yml` | Keeps a separate workspace and cache under `legacy/tbg-classic/moba/`. Filters include its imported Classic sources and assets. This workflow has read-only permissions. |
| `backend-release.yml` | Requires a successful same-repo CI run from the exact current main push and a relevant Classic backend candidate. Preserves `server-<SHA>`, manifest, provenance, contract/schema and host slot controls. |
| `web-release.yml`, `static-release.yml` | Use the same reviewed-main gate and compare each eligible event to its last published family candidate. Keep the existing immutable artifact identities, static public admin boundary, and independent web/static promotion paths. |
| `native-release.yml` | Preserves scoped validation and protected native main package identities. Published desktop inputs require a matching version and notes. Production promotion uses reviewed same-source artifacts instead of rebuilding a production release directly from a tag dispatch. |
| `android-release.yml` | Preserves Classic-only Android checks, locked SDK/tool/signing inputs and exact-byte reviewed-main promotion. This beta family does not add any Origins mobile work. |

The backend, web and static relevance comparison uses actual Git trees so
the path-only move does not look like a payload change. Root Origins
changes are out of Classic scope. Relevant shared settings and Classic
changes are compared in scope. An Origins-only main update does not act as
a catch-up launch for an older Classic change. The next qualifying Classic
or shared event still compares with the last published artifact. A
fast-forward batch whose final first-parent change is Origins-only can
defer an earlier Classic change until the next qualifying event. A missing
or incomparable publication base fails release eligibility.

## Operations and external settings

- Write-capable publication jobs require the opt-in
  `TBG_CLASSIC_RELEASE_ENABLED=true` as well as the existing origin, ref,
  provenance, and prerequisite gates. PRs, execution refs and tag pushes
  do not promote production under these definitions.
- Exact-source manual promotion remains a reviewed-main path with the
  original protected names and provenance. Validation artifacts and Origins
  outputs have no production identity. The previous direct desktop-tag
  rebuild path cannot publish a package.
- The variable gates only workflow definitions containing it. Older
  historical refs and already-created workflow runs retain their
  definitions. Owners control GitHub reruns, dispatch access, workflow
  enablement, app permissions, environment settings and required status
  rules. Verify those settings independently before enabling publication.
- The unchanged Classic host controllers continue to accept only the
  existing release families and expected workflow identities, digest,
  ancestry, contract/schema and attestation gates. The live controller
  configuration, timers, receipts, endpoints, current packages, secrets,
  databases and credentials were outside local validation.
- Local P02 ran no hosted build or production workflow. Keep the migration
  refs local. Record a hosted CI run and source/candidate/attestation
  evidence before the owner considers changing production enablement.

See the [phase report](../phases/P02-REPORT.md) for verified cases and deferrals.
