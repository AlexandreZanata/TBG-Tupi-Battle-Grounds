# Classic to Origins reuse matrix

These are P00 dispositions. Any reuse is a later change with its own attribution and validation. All entries keep their originals in the preserved Classic source.

| Component | Original path | Decision | Rationale | License / coupling | Planned destination and evidence |
| --- | --- | --- | --- | --- | --- |
| MatchState, seat, BattleLine, duel Shop, matchmaking | `crates/tbg-core/`, `crates/tbg-server/` | Reimplement | World ownership, account identity and persistence require independent rules. | Project terms. Remove all match-state, player-seat and round-economy coupling. | Origins world core/server. Prove intended authority and persistence through Origins contracts and focused tests. |
| 1v1 client, dedicated server, balance lab and updater | `crates/` | Keep in Classic | Preserve the existing playable and releasable game as an independent workspace. | Project and dependency terms, plus notices. Keep the original runtime, feature graph and SQLite schema. | Classic workspace. Verify manifest and local Practice/online checks. |
| 5v5 gameplay and assets | `moba/`, `docs/moba/` | Keep in Classic | Independent prototype with Classic sibling source and asset imports. | Project terms plus asset notices. Retain the original relative paths. | Classic MOBA workspace. Verify both lockfiles and direct path consumers. |
| Historical Unity/Nakama/Python tree | `archive/` | Historical reference | Preserve pre-2.0 lineage in place under the active read-only rule. | Archived notices, MB-Lab/Mixamo terms, and other original terms. | Read-only archive. Verify object integrity and record missing historical external assets. |
| Binary wire patterns and utility code | `crates/tbg-core/src/protocol.rs`, `crates/tbg-server/src/` | Reuse after review | Bounded frames, fixtures, error mapping, and small independent helpers can inform the new implementation. | Project and dependency terms. Sever all 1v1 wire types and state dependencies. | Origins protocol/core. Verify independent imports, fixture compatibility policy and frame bounds. |
| Accounts, recovery, sessions and storage schema | `crates/tbg-server/src/auth/`, `crates/tbg-server/src/store/` | Reimplement | New character authority and PostgreSQL require new contracts. | Project and dependency terms. Share neither token namespace nor database. | Origins server. Prove lease/generation, revocation and durable writes in isolated environments. |
| Metrics and load scenarios | `crates/tbg-server/src/`, `scripts/performance*.py` | Reuse after review | Use proven measurement methods and structured logging ideas. | Project terms. Remove Classic assumptions about match throughput, slots and databases. | Origins instrumentation and load client. Verify the real wire flow, and record reproducible local load evidence. |
| Tooling, tests, and release provenance | `.github/`, `scripts/`, `deploy/`, crate tests | Reuse after review | Retain local resource and CI checks, and learn from exact-source releases. | Project terms plus upstream action/tool licenses. Keep the Classic release namespace and trust paths scoped to Classic. | Origins validation/CI. Audit triggers, adopters and artifact identities before any publication. |
| Brand, art and audio | `art/`, `crates/tbg-client/assets/`, `web/` | Reuse after review | Origins needs an original style and may carry over compatible project identity only after review. | Visible attribution, asset-specific rights, fonts, and third-party notices. Remove runtime paths, Classic models and incompatible assets. | Origins assets if authorized. Record source, license, transitive dependencies, and desktop visual evidence. |

## P03 implementation boundary

The Origins stack and its dependency graph are specified in
[ADR-0005](../decisions/ADR-0005-origins-stack.md) and
[C002](../contracts/C002-architecture-and-dependencies.md). Reuse from
Classic is limited to separately reviewed material or general practices.
Rust crate dependencies, direct source inclusions, runtime data and accounts,
SQLite, release identities and Classic asset paths are outside the Origins
graph. New visuals and gameplay data follow
[C014](../contracts/C014-content-and-assets.md).
