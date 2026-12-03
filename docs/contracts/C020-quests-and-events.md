# C020 — Quests and events

**ID** — `C020`

**Version** — 0.2.0

**Status** — Seasonal events are implemented in the Technical Preview. Quest progression remains planned.

**Owner** — Origins gameplay and event maintainers.

**Consumers** — Authoritative gameplay, future quest projection, persistence, economy and operators.

## Scope

Plan objective progression and scheduled world events using trusted game
events. The preview keeps its direct qualifying defeat reward under
[C012](C012-combat-and-life-cycle.md) and [C016](C016-inventory-and-economy.md).
The seasonal scheduler persists preview occurrences, regional presentation and World Boss admissions. The quest journal remains planned.

## Inputs and outputs

A future versioned `QuestId` or `WorldEventId` identifies a definition
under [C014](C014-content-and-assets.md). A stable occurrence identifies
a subscription, cycle or scheduled window. Authoritative events carry
a stable source event ID and relevant character/region context. Future
outputs are eligibility, objective progress, completion and a
server-authored payout or typed rejection routed through C016.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C020-I01` | Update progress only from eligible authoritative events, never from a client report of completion. |
| `C020-I02` | Apply progress at most once per eligible event and objective within one character and quest occurrence. The same event may satisfy distinct configured objectives only under an explicit rule. |
| `C020-I03` | Bind a completion payout to its immutable completion entitlement and C016 transaction. A replay or simultaneous claim cannot grant it twice. |
| `C020-I04` | Activate events from server-owned schedule and eligibility rules. Translate due service-time schedule transitions into ordered simulation inputs without reading a wall clock in core. |
| `C020-I05` | Interpret progress against the admitted definition revision and occurrence. A content update, expiry or replay cannot silently transfer earned credit to another occurrence. |

## Limits and open decisions

The experimental seasonal content carries up to 16 definitions, each with
an annual, monthly, weekly, UTC fixed-date or operator-managed schedule.
The scheduler uses PostgreSQL IANA time zone data and skips missing civil
dates, including February 29 in non-leap years. UTC start instants are
the stable IDs of recurring occurrences. Manually created occurrences use
a separate millisecond identity range. Keep scheduling outside the fixed step from
[C004](C004-simulation-and-time.md).

## States and errors

Future quest state is eligible → active → complete → settled, with
explicit withdrawn or expired outcomes. Seasonal event states are Scheduled, Preparing, Active, Closing, Completed and Cancelled. Closing stops admission and preserves already authorized settlement. An invalid occurrence, stale revision,
unqualified event or duplicate event cannot increment progress. A claim
without its C016 commit stays pending or visibly failed.

## Concurrency and security

A responsible owner serializes progress by character and occurrence.
Validate eligibility before any expensive calculation. Do not trust
client timestamps, region assertions or event IDs. Cross-region events
must retain event identity and route authority through the owning
boundaries.

## Persistence and compatibility

Persist accepted contributions and completion identity sufficiently to
deduplicate and restore the effects this future feature promises. Ties
between progress and payouts require an explicit transaction or durable
retry contract. Keep revision, event, occurrence and receipt meanings
stable across migrations.

## Acceptance and evidence

Future fixtures replay one source event, race a completion claim, restart
after its commit, change catalog revision, and exercise closed-window
arrivals. The implementation must prove persistence with real database
transactions. P05 records a draft design only.

## Planned implementation and evolution

Plan quest content, scheduler and persistence after the preview and owner
prioritization. Before implementation, resolve source-event ordering,
power limits and occurrence migration with C014–C016 and
[C028](C028-privacy-and-monetization.md).
