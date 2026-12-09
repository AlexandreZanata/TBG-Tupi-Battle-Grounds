# C012 — Combat and life cycle

**ID** — `C012`

**Version** — 0.1.0

**Status** — Partially implemented. P10 verifies one mounted strike, creature defeat and durable player respawn. Balance measurement remains pending.

**Owner** — Origins authoritative combat maintainers.

**Consumers** — Region simulation, creatures, session and passage handling, settlement, replication and client presentation.

## Scope

Resolve the preview's single targeted `contact-strike` definition, proposed
for both a mounted character and its creature opponent. The capital is safe,
and the initial PvE encounter stays in the outer forest habitat defined in
[C013](C013-creatures-and-ai.md). Player-versus-player damage, group reward
shares, attacks across regions and additional attacks are planned separately.

## Inputs and outputs

`AttackTarget` in [C007](C007-wire-protocol.md) supplies a generation-aware
public target in the active region view. The authenticated lease and owner
supply the actor. Creature attacks are server-authored candidates under
C013. Runtime uses the fixed combat phase of [C004](C004-simulation-and-time.md),
the post-movement positions, immutable catalog and each actor's current HP
and cooldown. A candidate resolves to a bounded `IntentResult` for a player
or an owner-local outcome for AI. Applied damage can yield a defeat event.
Only a committed C016 receipt confirms an economic result.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C012-I01` | At application, require live actor and target, current region and generations, a valid PvE pairing inside the enabled habitat, inclusive configured reach and clear center-to-center line under C005 authored obstacles. Resolve range with widened squared integer distance on committed positions. |
| `C012-I02` | Resolve player candidates in the canonical per-region ingress order after movement. Resolve due creature candidates afterwards in ascending stable handle order. Recheck state before each application so a defeated actor cannot strike and an already defeated target cannot take another lethal hit. |
| `C012-I03` | A strike is immediate in its valid combat phase and consumes the actor's cooldown only when it applies damage. Set `nextReadyTick = appliedTick + cooldownTicks` with checked arithmetic and accept on equality. Clamp remaining HP at zero. Invalid, stale, blocked, cooling-down or capacity-rejected candidates change neither HP nor cooldown. |
| `C012-I04` | A first eligible hit that takes a live creature from positive HP to zero produces one authoritative `DefeatEvent` containing C013's stable `DefeatEventId`, the final hitter's admitted `CharacterId`, and the pinned catalog reward operation. Earlier hits, environmental removals and repeated inputs confer no additional reward. |
| `C012-I05` | Reserve bounded settlement request and completion capacity before applying a reward-bearing lethal hit. On reservation failure reject that hit as `Busy` without committing damage or cooldown. Once the event is emitted, only C016 can acknowledge the result as durable. |
| `C012-I06` | Player defeat disables movement, attack and passage. Respawn returns the same durable character to Explorer City (the first region with a protected arrival pad), PvE or PvP, or to its own pad when the defeat happened there, with a new runtime lifetime and view epoch (owner decision 2026-12-07, recorded in `docs/evidence/ORIGINS-0.9.4.2-HOTFIX-2026-12-07.md`). Only a PvP defeat is shielded on arrival. Complete the C015 location fence before activating that life. |
| `C012-I07` | Preserve accepted combat at authoritative tick boundaries. Detach blocks the player's new activity and fresh hostile acquisition against the detached character. Previously committed encounter activity may resolve during bounded retention. Reject passage while defeated, respawn pending or combat-locked. |

## Limits and open decisions

| Preview parameter | Proposed default | Proposed validation bound |
| --- | --- | --- |
| Contact reach | 250 cm center-to-center | Integer 1–1,000 cm |
| Strike damage | 10 HP | Integer 1–10,000 HP |
| Per-actor cooldown | 20 logical ticks | Integer 1–1,200 ticks |
| Combat lock | 60 logical ticks after last applied strike for both participating actors | Integer at least cooldown, at most 12,000 ticks |
| Character respawn delay | 60 logical ticks from defeat | Integer 1–12,000 ticks |
| Detached combat retention | Hard deadline 20 seconds from detach, inclusive of C010's proposed 10-second basic grace | Apply through a server-owned bounded expiry input at a region tick boundary |

Character HP is defined by C011 and creature HP by C013. Obstacle contact
along the attack line blocks the strike, including tangency to a closed
obstacle. All values are proposals loaded through C014 and checked for safe
geometry, arithmetic and timer relationships. No separate ability selection,
wind-up queue or PvP duel mode is needed for this loop.

## States and errors

Player state progresses `Alive → Defeated → RespawnPending → Alive`.
The combat lock of a living participant expires when its logical deadline
is reached without renewal from an applied strike. Movement stays available
while alive and combat-locked so the player can retreat. A passage request
returns a rule rejection until the lock is clear and the C017 boundary can
resolve all old admitted effects. A player may keep an in-world target
highlight on the client, while every new attack undergoes fresh checks.

On defeat the server clears the movement setting. If the eligible pad or
storage is unavailable, keep the character fenced with a recoverable error
and one bounded pending retry. No activity starts from an assumed respawn.
Respawn resets life-local HP and cooldown after location confirmation, then
establishes a fresh C007 view. On detach, C010 basic grace applies.
A pre-existing hostile relationship may still act under C013 while the
detached character's combat lock is active and the hard deadline has not
been reached. The region processes the externally scheduled expiry before
any subsequent targeting phase. End detached combat retention early on
deactivation eligibility, without undoing effects already applied.
Keep C006 admission charged while the character remains resident.

## Concurrency and security

Only the region owner decides hits. Resolve phases deterministically and
publish terminal receipts in contiguous sequence order per connection
after authoritative outcomes are known. Later movement-setting processing
within the same tick cannot emit an out-of-order receipt ahead of an
earlier strike. Use the C007 result classes. Unavailable settlement
capacity maps to `Busy`, stale view to `StaleView`, obsolete targets
to `UnknownTarget` and other ineligible attacks to `RuleRejected`.
A wire candidate cannot choose damage, deduct HP, choose the recipient
or supply a defeat ID or reward amount.

## Persistence and compatibility

HP, cooldowns and encounter state are transient preview data. Keeping a
resident actor through an ordinary reconnect preserves that state. C015
owns confirmed location and C018 owns recovery when runtime state is lost.
C016 binds settlement to durable operation and effect identities.
A lost volatile, uncommitted defeat may stay uncredited after process
failure. A retry for a committed defeat reads its existing receipt.

Initial C007 `AttackTarget` can activate only in the gameplay phase under
its versioned support policy. Private HP/cooldown results, any public
combat feedback and reward DTOs require an explicit compatible wire
revision decision under C007 before P10/P11 exposes them. Use indexed
content to identify the action. Local prediction cannot commit combat.

## ADR-0024 amendment

C012-I01 contact is measured between body edges: the attack's `range_cm`
plus both entities' footprint half extents, between centers, with the same
clear-line rule. The preview range is 180 cm, so the starter mount and the
forest creature keep a 250 cm reach. Strikes on herd members follow the same
eligibility, apply damage and cooldown, and grant the herd's experience on
defeat instead of the C016 reward.

## ADR-0044 amendment (reach with contact volumes)

`range_cm` and the C012-I01 formula are unchanged. With Dynamic Body Contact, an attack also reaches its target when the edge-to-edge gap between the two catalog contact volumes is within `range_cm` and the line is clear. This applies to player strikes and shots, fauna strikes and the creature's strike. It only adds to the footprint-circle reach, so no strike that reached before is lost, and a body the solver holds at another's surface can always strike it.

A fauna charge strikes every character whose contact volume its own comes within `BODY_GAP_CM` of. A push is never an attack: it produces no attack result, damage or crime.

## ADR-0070 amendment (Ancestral Arena)

A region may declare an arena field (an ellipse). On it, and only between two declared
entrants who are either both free fighters or on opposite sides of the same live bout,
player blows are allowed even inside a Green protected zone. Such a blow is **not** judged:
no crime, combat tag, standing change, weapon/gear/outfit wear, incapacitation, death or
`LifeEvent`. Entrants fight on temporary pools; their durable health is held at entry and
returned untouched when they leave. At zero on the field the entrant is knocked out: it
loses any combat lock and is placed at a preparation point with a rejoin wait. Every other
blow that touches the field (spectator, boundary crossing, opposite sides of different
bouts, countdown) is rejected like any other refused player hit, and an explorer in combat
or a fugitive cannot enter. Invariants `ARENA-I01`..`ARENA-I13` live in
[ADR-0070](../decisions/ADR-0070-ancestral-arena.md) and are tested in
`crates/tbg-world-core/src/region/arena/tests.rs`.

## Acceptance and evidence

P10 fixtures cover exact reach, blocked line, same-region and generation
checks, player-versus-player rejection, cooldown boundaries and two
near-simultaneous lethal candidates. Verify one applied lethal hit, one
recipient, one event, and no strike from an actor defeated earlier in the
combat phase. Exercise a full settlement queue before a lethal transition
and show unchanged damage or cooldown until a slot is available. Verify
detached control rejection, bounded retained hostile effects, combat-lock
passage rejection, a durable respawn in Explorer City and stale checkpoint or
view rejection. P05 supplies design evidence. PostgreSQL race and retry
proof belongs to C016 and P10.

## Planned implementation and evolution

P06 defines the validated combat content shape and fixture inputs. P10
implements the authoritative damage, cooldown, defeat and settlement
transition in the core and server. P11 validates the documented target,
damage, defeat and commit feedback on each desktop target under C022.
Competitive combat requires a separate C021 revision.
