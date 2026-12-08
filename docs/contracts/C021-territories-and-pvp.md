# C021 — Territories and PvP

**ID** — `C021`

**Version** — 0.1.0

**Status** — Draft. Territory conflict and PvP are planned beyond the Technical Preview.

**Owner** — Origins competitive world and region maintainers.

**Consumers** — World simulation, [future groups and clans](C019-social-and-clans.md), admission, replication and operations.

## Scope

Plan explicitly bounded player conflict and contestable territory in
one logical world. The preview attack handles the one PvE species under
[C012](C012-combat-and-life-cycle.md). Player attacks, clan war settlement
and territory ownership have future implementation gates.

## Inputs and outputs

A versioned definition identifies a future `TerritoryId`, owning region,
authored boundaries and permitted conflict windows. Authoritative
registration supplies eligibility and the controlling authority. Outputs
include a durable ownership transfer or a governed denial, and a scoped
public participation or combat view under [C006](C006-aoi-and-replication.md).

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C021-I01` | Combat between players is eligible only inside an explicitly active conflict mode with valid actor, target, region, registration and current authoritative state. |
| `C021-I02` | A territory has a single controlling authority. Contest settlement changes durable ownership once with a versioned result and auditable causal window. |
| `C021-I03` | Bound admitted participants and reservations before publishing conflict state. If capacity cannot retain visibility of effective threats, reject new admission before granting participation. |
| `C021-I04` | Maintain authority fences during transfer, disconnection, side change and settlement. A stale actor or owner cannot publish combat or ownership mutations. |
| `C021-I05` | Production activation requires reviewed schedules, eligibility, moderation and conflict resolution rules, with evidence that ordinary preview areas remain safe. |

## Limits and open decisions

Participant cap, contest boundaries, enrollment, ownership rules,
eligibility, timing, anti-abuse, balanced power and reward policies are
owner decisions. Server time rules for a future schedule remain outside
core time under [C004](C004-simulation-and-time.md). No physical worker
distribution is required for this contract.

## States and errors

A contest may progress scheduled → registration → locked roster → active →
settling → closed or canceled. A late, ineligible, full, closed or
cross-boundary request has a bounded rejection. Rules must explicitly
cover ties, no-shows, interruptions and unresolved durable settlement
before play.

## Concurrency and security

The current owning region validates actions, and one settlement owner
serializes the outcome. Clan assertions from clients are not proof of
membership. Gate entry and departure by the active region and membership
revisions. Detect stale authority with [C017](C017-region-handoff.md) before
accepting play or ownership writes.

## Persistence and compatibility

Persist ownership, contest version, eligibility window and settlement
identity sufficient for recovery and audit. Public projections expose
permitted participation and outcome. Private reports and credentials are
handled by [C028](C028-privacy-and-monetization.md) and
[C023](C023-security-and-administration.md).

## ADR-0070 amendment (Ancestral Arena)

The arena is consensual combat inside a Green region: entering is an explicit request near
the field, a bout starts only from an accepted challenge, and there is no global
matchmaking. Arena fights never create Forasteiro, Fugitivo or Bandido status, never pay a
justice reward and never drop loot; prior crimes stay as they were and a fugitive may not
enter, so the arena cannot launder reputation or shelter a fight already under way.
Defeat costs no item, coin, mount, experience or genetics. Statistics are kept for a
future ranking; there are no bets.

## Acceptance and evidence

Future fixtures must test safe-region protection, race at the participant
cap, an ownership retry, stale authority during crossing, interrupted
contest settlement and a complete crowded-area view. P05 supplies draft
requirements. No conflict or territory implementation has been verified.

## Planned implementation and evolution

Schedule after the preview, verified public abuse controls and an owner
decision on gameplay rules. Region clustering and crowded tests need
separate load and recovery evidence under C024 and C025.
