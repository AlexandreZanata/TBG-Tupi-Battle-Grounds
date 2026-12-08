# C015 — Persistence and migrations

**ID** — `C015`

**Version** — 0.1.0

**Status** — Partially implemented. P07 through P10 verify PostgreSQL migrations, durable identity and position, local passage receipts and independent reward settlement.

**Owner** — Origins server persistence maintainers.

**Consumers** — Character and credential services, region owners, transfer coordinator, economy, and operations.

## Scope

Define the logical PostgreSQL schema, write ownership, and durable operation
boundary for the Technical Preview. Use the isolated Origins database from
[ADR-0009](../decisions/ADR-0009-origins-persistence.md). Keep ordinary
simulation and its transient entity state in memory. C016 owns economic
effect identity, C017 owns transfer outcome resolution, and C018 owns
recovery and operational cutover. Classic state and account registration are
outside this scope.

## Inputs and outputs

The storage boundary receives typed requests from the authoritative service:
character creation or read, credential issuance or revocation, a captured
location checkpoint or respawn, a transfer, or a reward settlement. A
completion carries the operation identity, the relevant durable revision
and a typed committed, rejected, unavailable or uncertain outcome. The
runtime applies a completion only to the matching pending operation.

Preview logical relations and their writers are as follows. `W`, `C` and
`R` mean `world_id`, `character_id` and `region_id`. All listed keys and
required fields are nonnull.

| Relation | Key and constraints | Owning writer and stored values |
| --- | --- | --- |
| `worlds` | PK `(W)` | Offline Origins provisioning. Active content catalog digest, exactly 32 bytes. |
| `regions` | PK `(W, R)`, FK `W → worlds`, unique `(W, region_content_id)` | Offline Origins provisioning. Stable C014 region ID and catalog mapping. |
| `characters` | PK `(W, C)`, FK `W → worlds` | Authenticated local provisioning expected by C010. Stores the validated initial `mount_content_id` from C011. Creation initializes a location and a zero balance in the same transaction with both revisions at one. |
| `character_locations` | PK and FK `(W, C) → characters`, FK `(W, R) → regions` | Region owner checkpoints and respawns in its own region. The C017 coordinator alone changes region in the handoff transaction. Stores signed `x_cm` and `z_cm`, positive `character_revision`, and checkpoint time for reporting. |
| `dev_credentials` | PK `token_digest` with length 32 bytes, FK `(W, C) → characters`, expiry later than issue time, nullable revocation time no earlier than issue | Local credential service alone creates, rotates or revokes records. Stores the C010 domain-separated digest, character binding, issue/expiry times and revocation state. |
| `character_balances` | PK `(W, C, currency_key)`, FK `(W, C) → characters`, `balance >= 0`, positive `economy_revision` | Economy transaction alone changes balance and revision after initialization. The current C016 currency key is the only admitted currency. Frozen history once `monetary_authority` is `ledger` (ADR-0036); `wallet_accounts` is then the balance of record. |
| `transfer_receipts` | PK `(W, C, transfer_id)`, FK `(W, C) → characters`, source and destination region FKs scoped to `W`, different source and destination, positive expected revision and result revision exactly one greater | C017 transaction alone writes an immutable terminal outcome of `committed` or `aborted`, request fingerprint, expected revision, requested destination and placement, result region/placement/revision, and record time. The result region equals the destination on commit and the source on abort. |
| `reward_receipts` | PK `(W, region_run_id, spawn_ordinal)`, FK `(W, C, currency_key) → character_balances`, origin-region FK scoped to `W`, positive ordinal/delta/revisions, nonnegative resulting amounts | C016 transaction alone creates an immutable receipt and the corresponding balance effect. Stores canonical request fields and digest, recipient, before/after balance and revision, and record time. |

Use signed `BIGINT` and check positive bounds for durable world, region and
character IDs, revisions and spawn ordinals. Reject values outside
`1..=i64::MAX` when converting the C007 `u64` representations to storage.
Location coordinates use PostgreSQL `INTEGER` and C004 signed centimeter
units. A checked region validator verifies bounds and traversability.
Transfer IDs and region-run IDs use opaque 128-bit PostgreSQL `uuid` values.
Use UTC instants for audit and credential expiry, separate from simulation
ticks. Keep operational time labels distinct from the time a DB commit was
confirmed. The PostgreSQL constraint definitions support independent
validation of keys, references, bounds and required fields.
[PostgreSQL 19 constraints](https://www.postgresql.org/docs/19/ddl-constraints.html)

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C015-I01` | Admit persistence only against the provisioned Origins database with the expected schema and catalog. Keep its database, roles, secrets, migrations and fixtures separate from Classic. |
| `C015-I02` | Perform SQL in bounded asynchronous storage work. The tick submits without blocking and only after capacity is reserved for both request and completion. Apply a typed, correlated completion at the owning boundary. |
| `C015-I03` | Condition each location write on `(WorldId, CharacterId, expected RegionId, expected CharacterRevision)` and advance revision exactly once. A checkpoint or respawn updates location only. A stale location write changes neither destination ownership nor rewards. |
| `C015-I04` | A handoff updates stored placement/ownership and records its terminal receipt in one transaction. A reward updates balance and records its receipt in one transaction. No successful outcome is reported until that transaction's committed result is known. |
| `C015-I05` | Preserve credential digest, character binding, issuance, expiry and revocation durably. Reject attach when durable verification or character load is unavailable. Keep session generations and transient simulation outside these rows. |
| `C015-I06` | Track numbered migrations with checksums under a serialized migration role. Refuse incompatible schemas and content mappings before admission. Recovery must never open a stale or incompatible database to simulate successful service. |
| `C015-I07` | Acknowledge committed effects only with local WAL flush enabled. A failed or unknown commit must not appear as success, a cleared lease/transfer fence, or an in-memory fallback for durable data. |

## Limits and open decisions

The preview proposes one captured dirty-location sample per character and
one scheduled checkpoint about every five seconds while location is
changing, measured with the server's monotonic clock outside the core.
The target applies only when valid checkpoints commit promptly. Supersede
older undispatched samples. Record actual confirmed checkpoint age.
Storage outages, queue saturation, and delayed commits can exceed five
seconds. This interval is neither a loss guarantee nor a deadline for
transfers or rewards.

Proposed process caps are 64 queued storage jobs and 8 in-flight jobs,
with at least 16 queue slots and 2 execution slots reserved for credential,
recovery, transfer and economic work. These are parts of the totals and
not additional capacity. Use bounded completions and per-operation
deadlines, with exact worker, pool and timeout tuning deferred to P07 and
measurement in P12. Permit one outstanding location operation per
character. For settled operation handling under disconnect, see C016/C017.

## States and errors

A request progresses admitted → in flight → committed, rejected, or
outcome unknown. A full queue defers or replaces unpublished movement
samples. A command requiring a nonreplaceable operation is denied before
the related mutation if its work and result capacity cannot be reserved.
Dispatch never confers success. A stale revision produces a typed conflict.
Retain or revalidate the current authoritative route before any subsequent
write. A confirmed storage failure keeps new durable work unavailable.
A timeout or lost response after dispatch enters reconciliation rather
than assuming rollback.

Before a transfer or same-region respawn, freeze old movement writes,
retire their undispatched samples, and settle or reconcile the currently
dispatched location operation. Respawn writes the validated safe pad
under the same conditional update and advances revision. Publish the
new view epoch only after confirming the reset. If a prior write may
still execute, keep the location flow fenced until it is resolved.
C017 owns the terminal abort protocol for an ambiguous handoff.
C018 describes rehydration after losing volatile combat or movement.

## Concurrency and security

For a given character, one authorized region supplies checkpoint samples.
The worker serializes location operations for that key. For transfer
commit, abort and resolution, take the same character location row lock
first, then read the receipt in a separate statement under Read Committed.
The receipt read then sees a prior lock winner's committed outcome.
An absent receipt alone does not authorize releasing the fence. A terminal
abort under that same lock can advance the unchanged source revision
and record the abort, preventing a delayed write of that transfer from
moving the character. If there is neither a terminal receipt nor proof
of safe cancellation, remain fenced under C017.
[PostgreSQL 19 Read Committed](https://www.postgresql.org/docs/19/transaction-iso.html#XACT-READ-COMMITTED)
and [row locks](https://www.postgresql.org/docs/19/explicit-locking.html#LOCKING-ROWS)

The wallet transaction serializes affecting writes on its wallet row and
arbitrates duplicate events by the global reward receipt key under C016.
Location and economy jobs update only owned rows and fields. Enforce
runtime role permissions, parameterized requests, finite database
deadlines, and no tokens or raw sensitive fields in logs. A timed-out
driver cannot bypass operation identity or revision checks on retry.

## Persistence and compatibility

Provision a dedicated Origins database and distinct migration owner and
runtime roles. Keep an explicit application identity marker, numbered
migration records and migration checksums. Install the marker only when
provisioning a deliberately selected empty Origins database. At startup
refuse an unrecognized or incompatible database and any unknown catalog
affecting stored IDs until a controlled migration or mapping is available.
Never overwrite incompatible state during startup. Apply migrations with
exclusive admission and compatible code, using transactional migrations
where supported and explicit verification before reopening. Preserve
C025's rollback and backup boundaries. Check local WAL durability settings
before treating a database commit as durable.
[PostgreSQL 19 WAL settings](https://www.postgresql.org/docs/19/runtime-config-wal.html)

## Migration 3 (ADR-0024)

`character_locations.experience` (`bigint`, 0..=4294967295, default 0) holds
durable experience. The runtime writes it with
`SET experience = GREATEST(experience, $value)` on the location writer,
outside the revision fence, because experience never decreases. Location
checkpoints, transfers and their receipts are unchanged.

## Migration 11 (ADR-0047)

`tbg_origins.character_appearance` holds one permanent look per character:
`recipe bytea` of exactly 48 bytes, `revision integer > 0`, `origin`
(`onboarding` or `first_customization`) and timestamps, keyed by
`(world_id, character_id)`. The runtime role may `SELECT` and `INSERT`,
never `UPDATE` or `DELETE`. `onboard` inserts the row in the onboarding
transaction; action `identity` inserts it alone for an onboarded explorer.
Both insert with `ON CONFLICT DO NOTHING` under the account row lock, so a
retry or a second look returns the stored row unchanged. The server reads
a stored recipe against the shipped catalog limits and refuses an
incompatible one as an incompatible schema. No existing table changes; the
legacy `appearance_id` stays and only stops changing once a row exists.

## Migration 1021 (ADR-0067)

Backend series migration `1021-chronicles.sql`, additive only:

- `chronicle_state` — one row per `(world_id, character_id)`: `campaign`
  (`pending`, `started`, `optional`; default `optional`), `tracked_quest`,
  `trust jsonb` (NPC id → percent), `titles text[]`, `charts text[]`,
  `contract_seed bytea` (16 random bytes), `daily_period`/`daily_paid`,
  `weekly_period`/`weekly_paid` and the journal `revision`. Existing
  characters are backfilled as `optional`; a character without a row gets an
  `optional` row on first load. Only `create_character` inserts `pending`.
  Runtime: `SELECT`, `INSERT`, `UPDATE`.
- `chronicle_progress` — one row per `(world_id, character_id, quest_id,
  occurrence)` with `quest_revision`, `status` (`active`, `ready`, `claimed`,
  `abandoned`, `expired`), `counts jsonb` (objective id → count) and the
  accepted, completed and claimed times in milliseconds. The write-behind
  upsert never changes a `claimed` row and, for the same `accepted_at_ms`,
  keeps the per-objective maximum and never turns `ready` back to `active`.
- `chronicle_claims` — the immutable settlement record, unique on
  `(character_id, quest_id, occurrence)`: coins (≤ 1000), whether they were
  clipped, items, trust, titles, charts and the catalog revision. Runtime:
  `SELECT`, `INSERT` only.
- `ground_drops.reserved_for bigint` — a guaranteed objective drop only that
  character may pick up (C-O05); `NULL` for ordinary drops.

The server checks `to_regclass('tbg_origins.chronicle_claims')`; without
the migration the Chronicles are unavailable and nothing else changes.
Loads read at most 64 open occurrences and the claims of one-time quests
plus the contract claims of the last 8 days.

## Migration 1022 (ADR-0070)

Backend series migration `1022-ancestral-arena.sql`, additive only:

- `arena_bouts` — one immutable row per finished bout, keyed by `(world_id, bout_key)`
  where `bout_key` is derived from the region, its run, the bout id and its start tick, so a retry
  writes nothing twice: region, kind, both sides, the winning side (or a draw), knockouts,
  live duration and the end time. Runtime: `SELECT`, `INSERT`.
- `arena_records` — wins, losses, draws and knockouts per `(world_id, character_id)`,
  credited only by the transaction that first inserts the bout. Runtime: `SELECT`,
  `INSERT`, `UPDATE`.

Neither table holds coins, items or experience: the arena never pays or charges. The
server checks `to_regclass('tbg_origins.arena_records')`; without the migration bouts still
run and statistics are simply not kept.

## Acceptance and evidence

The prerequisite fixture upgrades an actual v1 database, rejects a migration gap and verifies that a denied statement leaves other storage work available. See [the repair evidence](../evidence/P08-PREDECESSOR-REPAIRS.md).

P07 applied the migrations twice on isolated PostgreSQL 18.7, recovered a
character and its position after restart, and verified that a denied SQL
checkpoint left the durable position and revision unchanged. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).
The same fixture passed again on PostgreSQL 19.0 after
[ADR-0016](../decisions/ADR-0016-postgresql-19.md).

Further checks cover incompatible-schema startup, worker saturation and
ambiguous commit. P09 tests checkpoint races with transfer and respawn,
terminal abort and crash recovery. P10 tests concurrent checkpoint and
reward settlement.

## Planned implementation and evolution

Put ordered Origins migrations under `migrations/` and the PostgreSQL
implementation in the planned server persistence module. P07 implements
identity and isolated database admission, P09 adds location and transfer
recovery, and P10 adds economic effects. Add columns or relations behind
versioned migration and replay rules before using them. Cross-host storage
fencing remains a future C017 profile and requires separate evidence.
