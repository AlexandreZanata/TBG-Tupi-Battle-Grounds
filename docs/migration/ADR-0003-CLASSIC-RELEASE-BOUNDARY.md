# ADR-0003 — Classic delivery during the Origins transition

**Status** — Accepted for P02 on 2026-11-30.

Keep the seven root workflow identities, the existing six-lane Classic
`check` aggregator, and the Classic host-controller trust policy. Run build
commands from the relocated Classic or MOBA workspace and key caches to their
respective locks. While Origins has no workspace, the required check reports
only Classic evidence.

Compare Classic source trees at the relevant Git revisions, accounting for
both layouts and shared inputs. A relocation commit leaves identical payload
paths comparable. Release selectors need the complete relevant comparison,
rather than the truncated file list from an API response. Restrict automatic
eligibility to reviewed main and a scoped change. Preserve the last
published candidate as the catch-up baseline for each applicable family.

Keep publication disabled by default with the repository variable
`TBG_CLASSIC_RELEASE_ENABLED`. Existing publisher jobs require it to be
`true` on top of their source, provenance, eligibility, and prerequisite
checks. Native and Android promotion use reviewed, exact-source artifacts.
Retain hosted validation and owner review as prerequisites before any
external enablement. Repository changes in P02 do not retrospectively
change older workflow definitions, GitHub settings or host controllers.

See [C025](C025-classic-delivery.md) and the [release risk audit](RELEASE-RISK.md).
