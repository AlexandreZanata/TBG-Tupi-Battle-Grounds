# C025 — Classic delivery boundary

**Version** — 0.1.0

**State** — Partially implemented. The local Classic scope and repository gates have evidence. Hosted publication evidence and Origins delivery are pending.

**Owner** — The project owner controls release enablement and external
GitHub/host configuration. The repository CI validates source changes.
Existing Classic host controllers consume their own approved artifact
namespaces and provenance.

| Invariant | Observable acceptance |
| --- | --- |
| `C025-I01` Scoped release inputs | Compare against the last published candidate using the Classic source tree at each SHA. A byte-identical relocation, Origins-only files and unrelated repository changes cannot request a Classic publication. Relevant shared configuration changes and substantive Classic payload changes remain visible. |
| `C025-I02` Reviewed publication source | Pushes from execution branches, PRs and tag pushes cannot promote Classic. Automatic publishing requires the existing reviewed-main CI/build and repository/source identity checks. Existing manual promotion accepts only the previously allowed exact-source reviewed artifacts. |
| `C025-I03` Fail-closed publication | Production-capable workflows require the explicit repository variable `TBG_CLASSIC_RELEASE_ENABLED` equal to `true` in addition to their existing release eligibility checks. Missing/incomparable baselines or invalid release provenance cannot authorize publishing. |
| `C025-I04` Stable trust and artifacts | Keep existing workflow identities, package/receipt names, contract and schema attribution, attestations and host acceptance rules. No Origins artifact is eligible for Classic production. |
| `C025-I05` Required status | Preserve the existing Classic `check` aggregator and the six required lanes. Any lane failure, unexpected skip or missing evidence fails the aggregate. Origins has no required runnable lane until it has a real workspace to verify. |

**Inputs and outputs** — Source and release SHAs, Git tree and protected
shared paths, workflow event and config, CI results, and candidate identity
produce a scope decision and a gated approval for packaging/promotion.
Comparison failures remain visible. Compatibility with old candidate paths
does not change the source or hash used in an attestation.

**Exclusions** — P02 has no production enablement, host/controller
modification, credentials change, or Origins publication workflow. It adds
no new claim about live Classic installs, package builds or desktop parity.

**Evidence** — See [P02 report](../phases/P02-REPORT.md) and the [Classic
preservation contract](C027-legacy-preservation.md).
