# TBG Origins contract index

Use this catalog to find the canonical rule for each domain. Authorship is
listed by accountable area and drafting phase. Dependencies in the table
are decision prerequisites. A contract can reference another domain for
later coordination without establishing a new dependency. Use the
[contract template](TEMPLATE.md) for additions.

Accepted means a design decision is available. Partially implemented or
Implemented describes existing behavior. Verified requires scoped
evidence. Planned contract means the document is still to be drafted.
See the [roadmap](../ROADMAP.md) for implementation gates.

| Contract | Authoring responsibility | Drafting phase | Prerequisites | State |
| --- | --- | --- | --- | --- |
| [C001 — Product and scope](C001-product-and-scope.md) | Product design | P03 | — | Accepted |
| [C002 — Architecture and dependencies](C002-architecture-and-dependencies.md) | Architecture | P03 | C001 | Accepted |
| [C003 — Identity and authority](C003-identity-and-authority.md) | Server and simulation | P03 | C002 | Accepted |
| [C004 — Simulation and time](C004-simulation-and-time.md) | Simulation | P03 | C002, C003 | Accepted |
| [C005 — Regions and navigation](C005-regions-and-navigation.md) | World simulation | P03 | C003, C004 | Accepted |
| [C006 — AOI and replication](C006-aoi-and-replication.md) | Server networking | P04 | C003, C004, C005 | Accepted |
| [C007 — Wire protocol](C007-wire-protocol.md) | Protocol | P04 | C003, C004, C014 | Accepted |
| [C008 — Transport and backpressure](C008-transport-and-backpressure.md) | Server networking | P04 | C007 | Accepted |
| [C009 — Client synchronization](C009-client-synchronization.md) | Client networking | P04 | C006, C007, C008, C022 | Accepted |
| [C010 — Accounts and sessions](C010-accounts-and-sessions.md) | Identity and sessions | P04 | C003, C007, C008 | Accepted |
| C011 — Characters and mounts | Gameplay | P05 | C003, C004, C014 | Planned contract |
| C012 — Combat and life cycle | Gameplay | P05 | C003, C004, C011 | Planned contract |
| C013 — Creatures and AI | World gameplay | P05 | C004, C005, C012, C014 | Planned contract |
| [C014 — Content and assets](C014-content-and-assets.md) | Content and art | P03 | C001, C002 | Accepted |
| C015 — Persistence and migrations | Persistence | P05 | C002, C003, C010 | Planned contract |
| C016 — Inventory and economy | Economy and persistence | P05 | C003, C012, C015 | Planned contract |
| C017 — Region handoff | World and persistence | P05 | C003, C005, C009, C010, C015 | Planned contract |
| C018 — World recovery | World and persistence | P05 | C015, C016, C017, C025 | Planned contract |
| C019 — Social and clans | Social design | P05 | C001, C010, C023 | Planned contract |
| C020 — Quests and events | Gameplay design | P05 | C001, C013, C016 | Planned contract |
| C021 — Territories and PvP | Gameplay design | P05 | C001, C012, C017, C019 | Planned contract |
| [C022 — Rendering and presentation](C022-rendering-and-presentation.md) | Client presentation | P03 | C001, C014 | Accepted |
| [C023 — Security and administration](C023-security-and-administration.md) | Security | P04 | C003, C007, C008, C010 | Accepted |
| [C024 — Observability and capacity](C024-observability-and-capacity.md) | Operations and capacity | P04 | C004, C006, C008, C026 | Accepted |
| [C025 — Delivery and operations](C025-delivery-and-operations.md) | Delivery and operations | P04 | C002, C023, C024, C026, C027 | Partially implemented (Classic only) |
| [C026 — Validation and agents](C026-validation-and-agents.md) | Validation and integration | P03 | C002 | Accepted |
| [C027 — Legacy preservation](C027-legacy-preservation.md) | Migration and delivery | P03 | C026 | Partially implemented |
| C028 — Privacy and monetization | Product and privacy | P05 | C001, C010, C023 | Planned contract |
