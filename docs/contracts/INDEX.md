# TBG Origins contract index

Use this catalog to find the canonical rule for each domain. Authorship is
listed by accountable area and drafting phase. Dependencies in the table
are decision prerequisites. A contract can reference another domain for
later coordination without establishing a new dependency. Use the
[contract template](TEMPLATE.md) for additions.

Accepted means a design decision is available. Partially implemented or
Implemented describes existing behavior. Verified requires scoped
evidence. Draft identifies an authored contract with design decisions still open.
See the [roadmap](../ROADMAP.md) for implementation gates and the [P13 evidence matrix](../evidence/ORIGINS-FOUNDATION-REPORT.md#contract-review) for invariant traces and observed scope.

| Contract | Authoring responsibility | Drafting phase | Prerequisites | State |
| --- | --- | --- | --- | --- |
| [C001 — Product and scope](C001-product-and-scope.md) | Product design | P03 | — | Accepted |
| [C002 — Architecture and dependencies](C002-architecture-and-dependencies.md) | Architecture | P03 | [C001](C001-product-and-scope.md) | Partially implemented |
| [C003 — Identity and authority](C003-identity-and-authority.md) | Server and simulation | P03 | [C002](C002-architecture-and-dependencies.md) | Partially implemented |
| [C004 — Simulation and time](C004-simulation-and-time.md) | Simulation | P03 | [C002](C002-architecture-and-dependencies.md), [C003](C003-identity-and-authority.md) | Partially implemented |
| [C005 — Regions and navigation](C005-regions-and-navigation.md) | World simulation | P03 | [C003](C003-identity-and-authority.md), [C004](C004-simulation-and-time.md) | Partially implemented |
| [C006 — AOI and replication](C006-aoi-and-replication.md) | Server networking | P04 | [C003](C003-identity-and-authority.md), [C004](C004-simulation-and-time.md), [C005](C005-regions-and-navigation.md) | Partially implemented |
| [C007 — Wire protocol](C007-wire-protocol.md) | Protocol | P04 | [C003](C003-identity-and-authority.md), [C004](C004-simulation-and-time.md), [C014](C014-content-and-assets.md) | Partially implemented |
| [C008 — Transport and backpressure](C008-transport-and-backpressure.md) | Server networking | P04 | [C007](C007-wire-protocol.md) | Partially implemented |
| [C009 — Client synchronization](C009-client-synchronization.md) | Client networking | P04 | [C006](C006-aoi-and-replication.md), [C007](C007-wire-protocol.md), [C008](C008-transport-and-backpressure.md), [C022](C022-rendering-and-presentation.md) | Partially implemented |
| [C010 — Accounts and sessions](C010-accounts-and-sessions.md) | Identity and sessions | P04 | [C003](C003-identity-and-authority.md), [C007](C007-wire-protocol.md), [C008](C008-transport-and-backpressure.md) | Partially implemented |
| [C011 — Characters and mounts](C011-characters-and-mounts.md) | Gameplay | P05 | [C003](C003-identity-and-authority.md), [C004](C004-simulation-and-time.md), [C014](C014-content-and-assets.md) | Partially implemented |
| [C012 — Combat and life cycle](C012-combat-and-life-cycle.md) | Gameplay | P05 | [C003](C003-identity-and-authority.md), [C004](C004-simulation-and-time.md), [C011](C011-characters-and-mounts.md) | Partially implemented |
| [C013 — Creatures and AI](C013-creatures-and-ai.md) | World gameplay | P05 | [C004](C004-simulation-and-time.md), [C005](C005-regions-and-navigation.md), [C012](C012-combat-and-life-cycle.md), [C014](C014-content-and-assets.md) | Partially implemented |
| [C014 — Content and assets](C014-content-and-assets.md) | Content and art | P03 | [C001](C001-product-and-scope.md), [C002](C002-architecture-and-dependencies.md) | Partially implemented |
| [C015 — Persistence and migrations](C015-persistence-and-migrations.md) | Persistence | P05 | [C002](C002-architecture-and-dependencies.md), [C003](C003-identity-and-authority.md), [C010](C010-accounts-and-sessions.md) | Partially implemented |
| [C016 — Inventory and economy](C016-inventory-and-economy.md) | Economy and persistence | P05 | [C003](C003-identity-and-authority.md), [C012](C012-combat-and-life-cycle.md), [C015](C015-persistence-and-migrations.md) | Partially implemented |
| [C017 — Region handoff](C017-region-handoff.md) | World and persistence | P05 | [C003](C003-identity-and-authority.md), [C005](C005-regions-and-navigation.md), [C009](C009-client-synchronization.md), [C010](C010-accounts-and-sessions.md), [C015](C015-persistence-and-migrations.md) | Partially implemented |
| [C018 — World recovery](C018-world-recovery.md) | World and persistence | P05 | [C015](C015-persistence-and-migrations.md), [C016](C016-inventory-and-economy.md), [C017](C017-region-handoff.md), [C025](C025-delivery-and-operations.md) | Partially implemented |
| [C019 — Social and clans](C019-social-and-clans.md) | Social design | P05 | [C001](C001-product-and-scope.md), [C010](C010-accounts-and-sessions.md), [C023](C023-security-and-administration.md) | Draft |
| [C020 — Quests and events](C020-quests-and-events.md) | Gameplay design | P05 | [C001](C001-product-and-scope.md), [C013](C013-creatures-and-ai.md), [C016](C016-inventory-and-economy.md) | Draft |
| [C021 — Territories and PvP](C021-territories-and-pvp.md) | Gameplay design | P05 | [C001](C001-product-and-scope.md), [C012](C012-combat-and-life-cycle.md), [C017](C017-region-handoff.md), [C019](C019-social-and-clans.md) | Draft |
| [C022 — Rendering and presentation](C022-rendering-and-presentation.md) | Client presentation | P03 | [C001](C001-product-and-scope.md), [C014](C014-content-and-assets.md) | Partially implemented |
| [C023 — Security and administration](C023-security-and-administration.md) | Security | P04 | [C003](C003-identity-and-authority.md), [C007](C007-wire-protocol.md), [C008](C008-transport-and-backpressure.md), [C010](C010-accounts-and-sessions.md) | Partially implemented |
| [C024 — Observability and capacity](C024-observability-and-capacity.md) | Operations and capacity | P04 | [C004](C004-simulation-and-time.md), [C006](C006-aoi-and-replication.md), [C008](C008-transport-and-backpressure.md), [C026](C026-validation-and-agents.md) | Partially implemented |
| [C025 — Delivery and operations](C025-delivery-and-operations.md) | Delivery and operations | P04 | [C002](C002-architecture-and-dependencies.md), [C023](C023-security-and-administration.md), [C024](C024-observability-and-capacity.md), [C026](C026-validation-and-agents.md), [C027](C027-legacy-preservation.md) | Partially implemented |
| [C026 — Validation and agents](C026-validation-and-agents.md) | Validation and integration | P03 | [C002](C002-architecture-and-dependencies.md) | Accepted |
| [C027 — Legacy preservation](C027-legacy-preservation.md) | Migration and delivery | P03 | [C026](C026-validation-and-agents.md) | Partially implemented |
| [C028 — Privacy and monetization](C028-privacy-and-monetization.md) | Product and privacy | P05 | [C001](C001-product-and-scope.md), [C010](C010-accounts-and-sessions.md), [C023](C023-security-and-administration.md) | Draft |
| [C029 — Living Skies](C029-living-skies.md) | World climate and presentation | CLM00 | [C004](C004-simulation-and-time.md), [C007](C007-wire-protocol.md), [C014](C014-content-and-assets.md), [C015](C015-persistence-and-migrations.md), [C022](C022-rendering-and-presentation.md) | Foundation implemented |
| [C030 — Lunar Frontier](C030-lunar-frontier.md) | Celestial light and expedition equipment | LUN00 | [C029](C029-living-skies.md), [C016](C016-inventory-and-economy.md), [C022](C022-rendering-and-presentation.md) | Partially implemented |

Visual asset production has its own contracts, ART-001 to ART-014, in the
[asset contract index](../assets/CONTRACTS.md). They complement C014, C022
and C026 and defer to them.

Persistent MMORPG backend foundation contracts, BE001 to BE026, live in
[docs/backend/contracts/BE001-BE026.md](../backend/contracts/BE001-BE026.md)
and extend C007, C010–C025 without breaking existing preview contracts. They
are Draft: each invariant is marked in-memory, partial or planned, because
`crates/tbg-world-backend` runs in memory and no binary wires it to the
network or to PostgreSQL yet ([backend status](../backend/STATUS.md)).
