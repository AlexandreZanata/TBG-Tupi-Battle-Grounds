# ADR-0020 — Authoritative combat in wire 1.2

**Status** — Accepted for P10.

## Decision

Advance the exact preview wire minor version to 1.2. Reuse the
`AttackTarget` intention and the established reliable/replaceable
transport split. Public snapshot rows add bounded HP and lifecycle state.
The recipient snapshot carries the authoritative contact-strike cooldown,
and the authenticated welcome includes its current wallet.

A private reliable reward notice uses the authoritative defeat identity
and carries committed receipt fields only after PostgreSQL confirms the
atomic balance effect. Pending or unavailable statuses do not imply a
reward. The client selects a visible target and presents the result.
The region owns target eligibility, cooldown, damage and death.

Keep the historical 1.0 and 1.1 byte fixtures and add exact 1.2 combat
fixtures. Applications negotiate no alternative version in the preview.
The maximum snapshot and reliable envelopes keep the existing limits.
See [C007](../contracts/C007-wire-protocol.md),
[C012](../contracts/C012-combat-and-life-cycle.md) and
[C016](../contracts/C016-inventory-and-economy.md).
