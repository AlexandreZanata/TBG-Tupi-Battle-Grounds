# C016 — Inventory and economy

**ID** — `C016`

**Version** — 0.1.0

**Status** — Partially implemented. P10 verifies atomic wallet and receipt settlement, exact replay after a lost result, conflict rejection and rollback in PostgreSQL 19.

**Owner** — Origins gameplay settlement and persistence maintainers.

**Consumers** — Creature/combat simulation, character projection, persistence, recovery, and client feedback.

## Scope

Settle one durable, nonnegative integer currency grant for a qualifying
authoritative defeat. Existing PvE reward eligibility belongs to C012/C013.
The currency is Tupi Coins (TC, internal key `reward_token`; [ADR-0036](../decisions/ADR-0036-tupi-coins-monetary-authority.md), [guide](../economy/TUPI-COINS.md)). Merchant counters buy, sell and barter stackable resources against a finite shared stock and a merchant treasury, with one receipt per character revision ([ADR-0037](../decisions/ADR-0037-universal-npc-commerce.md), [guide](../economy/NPC-COMMERCE.md)). The three Outpost farmers also settle private material barter in PostgreSQL under the farmer rule in GAME-DESIGN. Each transfer atomically updates a character bag, the farmer stock and an immutable receipt with balanced item quantities. The reward wallet is independent. Player-to-player trade, marketplace transfers, public
monetization and real-money balances are future work. Future item quantities
and currency balances use bounded nonnegative integers under a reviewed
capacity and ownership model.

## Inputs and outputs

C012/C013 authorize one beneficiary and one configured reward operation when
the valid hit reduces the creature to zero HP. The region produces an
immutable internal `RewardIntent` bound to the acting character and the
defeated creature lifetime. It reserves capacity under
[C015](C015-persistence-and-migrations.md) before accepting the reward-bearing
lethal state change. The authority inputs are `WorldId`, origin `RegionId`,
`DefeatEventId`, beneficiary `CharacterId`, reward content key, full
gameplay `CatalogDigest`, currency key and positive integer delta.

`DefeatEventId` is the pair `(RegionRunId, SpawnOrdinal)`. The trusted runtime
supplies a fresh server-issued 128-bit run UUID for each region incarnation
and the core assigns a positive monotonic spawn ordinal per creature
lifetime, checked against the signed `BIGINT` range. Preserve the pair during
the same lifetime, including aggro/leash reset and settlement retries. A
respawn owns a new ordinal. A new run uses a fresh UUID. Client input,
calendar time, retry count, ECS handles and lease changes do not determine
the pair. Tests may supply a fixed run ID as a replay input. Production
allocation must prevent reuse within the world.

The storage identity is `(WorldId, RegionRunId, SpawnOrdinal)`, scoped
globally to the world. The receipt permanently binds the original
beneficiary for that defeat. A competing request with the same identity
and another character is a conflict. A transfer or reconnect does not
change an already authorized beneficiary. Only the server constructs a
settlement request or retries it internally.

A private result contains the identity, committed delta, prior/resulting
balance and prior/resulting `EconomyRevision`, or a bounded pending or
rejection status. The receipt and resulting authoritative wallet are
visible only to the currently authorized beneficiary or a permitted
operator. The exact private delivery DTO is a versioned C007 extension
before P10. Intake acknowledgments and public defeat feedback cannot
present the reward as settled.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C016-I01` | Only an authoritative C012/C013 defeat for the current creature lifetime can create one immutable reward request. Client commands, revisions, retries or reconnect cannot create another operation for the same lifetime. |
| `C016-I02` | The unique receipt and wallet effect commit in one PostgreSQL transaction. A delivered success corresponds to a known committed result. |
| `C016-I03` | A same-identity, same-payload retry returns the original receipt without changing balance or revision. A same-identity, different-payload retry fails as a conflict without disclosing the other request or balance. |
| `C016-I04` | Use checked integer arithmetic and durable constraints. A reward never makes a balance negative, wraps a value, or overwrites a prior economy revision. |
| `C016-I05` | Location, lease and region revisions do not substitute for the wallet revision. A location checkpoint, respawn or transfer cannot undo an economic commit. |
| `C016-I06` | On storage failure, exhaustion or unknown completion, never claim success or mint to a volatile fallback. Reconcile by the original identity using authoritative storage. |
| `C016-I07` | Retry while the original immutable intent remains available. Restart can return an existing committed receipt. An unrecorded defeat lost with the only volatile intent cannot be recovered or silently regenerated. |

## Limits and open decisions

A new character starts at a recorded zero balance. The only preview
currency is `reward_token`, with a proposed grant of one token for the
catalog's `forest-encounter-reward`. Tuning lives in approved gameplay
content rather than packet values. Positive deltas, nonnegative balances,
and revision increments must stay in the PostgreSQL signed `BIGINT`
range. A balance or revision that cannot accommodate the change fails
without a receipt or a partial effect. C015 sets the storage capacity
reservation, bounded retries and pending-result accounting at the call
site. Additional currencies or non-defeat operation types need a reviewed
schema and compatibility decision. C028 governs data retention and
allows no real-money interpretation of the preview balance.

## States and errors

Award state progresses authorized → admitted → completed or pending
reconciliation. If either request or completion capacity is absent at
lethal intake, apply C012's `Busy` outcome before mutating that hit.
If a transaction fails definitively before commit, both effect and
receipt are absent. A known transient failure may retry the same intent
within its budget. A conflicting replay or arithmetic rejection is a
typed failure. If PostgreSQL commits before the response is lost, the
retry reads the same receipt and returns its recorded result. When commit
is uncertain or PostgreSQL is unavailable, keep it unresolved within
the bounded process policy. Show a nonfinal result or recover on attach
from the current wallet and compatible private receipts. The preview keeps the uncommitted defeat intent only in bounded
process memory. After losing that intent, recovery returns committed
state and records the limitation. A durable defeat outbox is future work. C018 defines process restart behavior.

## Concurrency and security

Run settlement outside the tick using the C015 storage boundary. In a
Read Committed transaction, lock the beneficiary's wallet row and read
the existing receipt in a separate statement. If present, compare the
entire versioned canonical tuple and return its recorded result on
equality. If absent, compute the checked result from the locked balance,
insert the immutable receipt under its world-scoped unique key, then
write the matching balance and next revision. Commit before releasing
a success to simulation. If two mismatched beneficiaries contend on
different wallet rows, the unique receipt key still permits one insert.
The loser rolls back the transaction, including any in-flight writes,
then re-reads the committed receipt in a new transaction and applies the
same tuple comparison. A wallet conflict, capacity error or stale socket
never grants authority to invent a new key.
[PostgreSQL 19 Read Committed](https://www.postgresql.org/docs/19/transaction-iso.html#XACT-READ-COMMITTED)

Canonical request v1 uses the following ordered bytes before SHA-256:

1. ASCII domain tag `TBG-ORIGINS-REWARD` followed by a zero byte and version byte `1`.
2. `WorldId`, origin `RegionId`, raw 16 UUID octets for `RegionRunId`,
   `SpawnOrdinal`, and `CharacterId`.
3. The 32 raw bytes of the gameplay `CatalogDigest`.
4. The C014 typed reward key and currency key in their respective field
   namespaces, each encoded as a one-byte length and its validated ASCII key
   bytes.
5. The positive currency delta.

Encode the integers of steps 2 and 5 as fixed eight-byte big-endian
representations after validating their signed storage range. Keys follow
C014's bounded key alphabet. Their field determines their type. The server
stores the exact versioned request fields and digest. Equality is exact
field equality, with digest verification, never hash equality alone.
This internal receipt encoding is independent of wire command order or
locale formatting. Keep credentials and private receipt identities out of
public projection and metric labels.

## Persistence and compatibility

Persist the immutable request fields and result via `reward_receipts` and,
under the ADR-0036 `ledger` authority, the monetary core (`wallet_accounts`,
balanced ledger entries and a `monetary_issuance` record); `character_balances`
from C015 is frozen history after the cutover. Receipt storage includes format version,
world/defeat identity, origin region, catalog digest, beneficiary,
reward and currency keys, delta, digest, prior/resulting wallet balances
and revisions, and recording time. Replays return the recorded result,
which may be older than the current wallet. Only a newer authorized
revision can replace the current private wallet projection. Preserve old
receipt format interpretation and uniqueness across migrations. Retention
or eventual compaction must preserve idempotency for any identity still
replayable, including recovery inputs.

## Quest rewards (ADR-0067)

`quest_rewards` is an enabled issuance source (`max_per_event` 1000, no
budget). A Chronicles claim mints through `monetary::mint` with operation id
`sha256("TBG-CHRONICLE-CLAIM:{character}:{quest}:{occurrence}")`, kind
`quest_reward` and event key `chronicle:{character}:{quest}:{occurrence}`,
in the same transaction as the `chronicle_claims` row, the stackable reward
items (`goods::apply`, all or nothing), trust, titles, charts and the period
paid counters. A replayed mint or an existing claim row returns
`AlreadyDone` and pays nothing; a bag without room rolls everything back
with `InventoryFull`. Reward and delivery items must be stackable (catalog
validation). A delivery takes up to the remaining count of each open
`deliver_item` objective from unreserved bag units and records the new
count in the same transaction; with nothing to take it is `MissingItems`.
The client sees the coins only in the view sent after the commit.

## Acceptance and evidence

P07 applied the balance and reward receipt schema in isolated PostgreSQL
and initialized a zero balance for a newly issued development character.
[P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md)

The Linux PostgreSQL 19 fixtures in the P10 integration at `163fd380`
exercised simultaneous final strikes, one private confirmed reward, and
recovery of the winner's wallet after restart. The settlement fixture
dropped a committed completion, reopened the writer, and replayed the
same request concurrently. Changed beneficiary and amount were rejected.
A denied balance write rolled back the corresponding receipt insert.
A stale location write and a historical receipt left the current wallet
intact. Focused core and server unit tests cover unavailable lethal
reservation and canonical request bytes. [P10 evidence](../evidence/P10-COMBAT-REWARD.md)

Real database overflow and additional payload variants such as catalog
digest and reward key remain open, along with an abrupt process stop
between settlement commit and publication. An unrecovered volatile
entitlement has the failure behavior defined in I07.

## Planned implementation and evolution

P10 introduces reward authorization and transactional settlement over the
P07–P09 database/session/transfer boundaries. Client UI exposes a pending
state separately from the committed result under C022. Broader economy
features require typed operations with the same repeat-safety properties.

The [Outpost Vault and two-weapon loadout](../decisions/ADR-0034-owned-stable-and-vault.md) separate carried equipment from personal storage at the lobby counter. A vault transfer needs the owning character at the counter and a matching revision.

The Outpost Vault extends C016's settlement rules to personal storage, pickup and field weapon carriage. [Personal Outpost Vault](C016-outpost-vault.md)
