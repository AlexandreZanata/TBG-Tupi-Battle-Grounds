# ADR-0070: Ancestral Arena — Sanctioned Competitive Combat Without Crime, Loss or Wear

> ADR-0076 moves the coliseum entrance to the western Explorer City portal. [Island routes](ADR-0076-continuous-island.md)

- **Status:** Accepted (tuning values are Proposed until measured and reviewed)
- **Date:** 2026-12-08
- **Catalog revision:** `31` (`SEAMLESS_FRONTIER_REVISION`, shared with ADR-0068/0069)
- **Wire protocol:** `1.34` (`0x1f Arena` intent, `0xa6 Arena` view)
- **Backend migration:** `1022` (`arena_bouts`, `arena_records`)
- **Contracts amended:** `C012` (combat and life cycle), `C021` (territories and PvP),
  `C005` (regions), `C007` (wire), `C015` (persistence), `C020` (quests)

## Context

The owner asked for a fifteenth region, the **Arena dos Ancestrais — Ancestral Arena**
(`ancestral-arena`), reached by road from the River Basin, where explorers can fight each
other by choice: duels, free combat and simple group bouts. Every existing PvP rule ties a
blow to the justice system (ADR-0063), durable health (ECO06), wear (ECO05, ADR-0056) and
loot (ADR-0057). Inside the arena none of that may apply, yet nothing outside it may change:
the arena must not launder crimes, heal for free, duplicate anything or reward arranged
fights.

## Decision

1. **Zones.** The arena region is entirely Green (`default_risk: green`). Its content
   declares one `arena` block (validated in `content/validate/arena.rs`): an elliptical
   **field**, two **preparation points** outside it, up to four **duel lanes** and two **team
   marks** inside it, and `tuning`. The stands, walkway and forecourt are ordinary Green
   ground: no blow lands there.
2. **Entrants.** An explorer becomes an *entrant* by asking (`Enter`) inside the field, or
   by asking within `entry_margin_cm` of it (a short clearance) and then stepping on; or by
   being placed on a lane or team mark when a bout starts. Asking requires: present and in
   control, alive, not combat-locked or tagged, not mid-mount, not fenced for a passage, not
   a Fugitive, not in a bout, and past the rejoin wait. Admission inside the field never
   happens implicitly: an explorer who walks on without asking is a spectator.
3. **Temporary pools.** On entry the explorer's durable health (`HumanVitals`, every
   `MountHealth`, and the live body's health) is held aside in `Character.arena` and the
   live pools are refilled. `RegionState::life()` returns the held values, so persistence,
   life views and consumables never see temporary health. On exit the held values return
   untouched: no free healing, no loss.
4. **Engagement.** For a player blow, arena law applies when either body is on the field or
   either is an entrant. Then the blow lands only when both are entrants on the field and
   either both fight on the free field or they are on opposite sides of the same **live**
   bout. Every other blow that touches the field is refused — no attack across the
   boundary, from the stands, on spectators, before the gong or into another bout. Allowed
   blows skip the Green protected-zone rule, `judge_hit`, `judge_kill`, combat tags, weapon
   wear, gear and outfit wear, incapacitation, death and every `LifeEvent`.
5. **Defeat.** At zero health on the field the entrant is **knocked out**: it leaves the
   arena, gets its held health back, loses any combat lock, is placed at a preparation point
   (its side's point in a bout, else the nearest) and waits `rejoin_ticks` before entering
   again. Walking off the field releases the entrant where it stands; losing control or
   being fenced sends it to a preparation point. Inside a bout any departure counts as that
   fighter's defeat. The field's guardians walk anyone who is not an entrant off the sand
   to the nearest preparation point, so spectators can neither body-block a bout nor stand
   inside a fight they cannot answer.
6. **Bouts.** A duel or group bout starts from an accepted challenge (`Invite` →
   `Accept`); there is no global matchmaking. Duels take a free lane; one group bout runs at
   a time with sides of up to `max_group_side`, built by the server from the two
   challengers' parties (each challenger need not lead its party; the challenger stands first
   on its side: inviter on side 0, invitee on side 1). A bout runs `Countdown` →
   `Live` → result: a side with nobody standing loses; at `bout_limit_ticks` the side with
   more fighters standing wins, otherwise a draw. Starting a bout clears the fighters'
   pending challenges.
7. **Challenges.** Challenges expire after `invite_ticks`; a repeated challenge renews the
   first; at most `MAX_INVITES` per region and `MAX_INCOMING_INVITES` per explorer. Explorers
   can refuse challenges (`SetInvites`). Fugitives can neither challenge nor be challenged.
8. **No rewards for fighting.** Knockouts and bouts grant no experience, loot, coins,
   genetics or justice standing. Bout results are recorded for statistics (wins, losses,
   draws) and Chronicles objectives only; the arena quests reward once per explorer, and
   their bout objectives count only bouts against distinct opponents.
9. **Recovery.** The region's arena state (bouts, challenges, clearances, rejoin waits,
   refusal switches) rides the region checkpoint image only when not idle, and each
   entrant's held health rides its `Character`. A character stored on the field wakes at the
   nearest preparation point.
10. **Crowd and NPCs.** The Arena Master, Instructor, Duel Organizer, Guardians, Handlers and
    spectators are presentation and quest NPCs; none is authoritative in combat.

## Invariants

- `ARENA-I01` Allowed field blows land inside a Green region and create no crime, tag or
  justice change.
- `ARENA-I02` A knockout returns exactly the held durable health, emits no `LifeEvent`, and
  places the fighter at a preparation point.
- `ARENA-I03` Re-entry waits `rejoin_ticks` after any exit.
- `ARENA-I04` No blow crosses the field boundary or lands on a non-entrant.
- `ARENA-I05` Fugitives and fighters in combat cannot enter, challenge or be challenged.
- `ARENA-I06` A duel runs challenge → accept → countdown (no blow lands) → live → result,
  and every fighter returns to its side's preparation point with its held health.
- `ARENA-I07` Group bouts require rosters headed by the two challengers and end when one
  side has nobody standing.
- `ARENA-I08` Losing control or leaving the field in a bout forfeits that fighter.
- `ARENA-I09` Arena state survives a checkpoint image; an idle arena adds nothing.
- `ARENA-I10` Nobody wakes up on the field.
- `ARENA-I11` Challenges can be refused, renew instead of piling up, expire, and are bounded.
- `ARENA-I12` Walking off the free field releases the explorer where it stands.
- `ARENA-I13` Only entrants stand on the field: anyone else on the sand (never cleared, or
  cleared but unable to fight) is walked back to the nearest preparation point.

## Proposed values

| Tuning | Value | Meaning |
|---|---|---|
| `countdown_ticks` | 100 (5 s) | gong delay after accepting |
| `bout_limit_ticks` | 3600 (3 min) | live window before the decision |
| `rejoin_ticks` | 200 (10 s) | wait after any exit |
| `invite_ticks` | 600 (30 s) | challenge lifetime |
| `clearance_ticks` | 400 (20 s) | time to step on after asking at the edge |
| `entry_margin_cm` | 600 | how near the field `Enter` may be asked |
| `max_group_side` | 5 | group bout side size |

Content (revision 31): region `ancestral-arena` (online id 15, bounds ±70 m, Green), field
centre `(0, 400)` with semi-axes 44 × 36 m, preparation points `(±5200, 400)` in the east
and west hall cuts, four duel lanes 14 m long and team marks 28 m apart. The region is
reached only by the `river-basin/arena-road` road, which leaves over the head of the
river because the west bank is Riparian Woods raptor ground (habitat plus charge reach)
and the arrival pad keeps clear of the Caiman Oxbow. The Arena Master (`arena_master`) and
the Duel Organizer (`arena_duels`) serve an `arena` counter capability that opens the
arena panel; the Combat Instructor hosts quests. The coliseum comes from the `arena_*` kit
through `tools/world/arena_kit_layout.py` in its open mode: the stands ring is a staircase of
axis-aligned rectangles whose notches reach the podium walk but never the tiers, the field
barrier is visual and only its gate posts block, so the field and the walkway stay clear
and ARENA-I13 is what walks non-entrants off the sand. Every obstacle box holds the pivot
of the piece drawn on it, so the client never dresses an arena box with rocks; pieces that
span several boxes also declare a footprint. The region uses 105 obstacles (88 coliseum,
17 forecourt). `MAX_OBSTACLES` rises from 128 to 192, the same as `MAX_STRUCTURES`
(ADR-0065), for this region and the Bandit City quarters; sweeps stay linear in the
obstacle count and other regions are unchanged.

The client seats a non-authoritative crowd on the kit's plinth terrace and treads, with a
guardian beside each field gate and handlers at the hitching posts (6, 12, 18 or 24
spectators by graphics profile); none of it collides or reaches the server.

## Consequences

- `apply_target_damage` redirects any damage on an entrant to the arena pools, so no other
  damage path can wear, incapacitate or kill an entrant.
- The server must refuse consumables and other life actions for entrants, and must not
  grant progression for arena knockouts.
- Ranking and tournaments can be built on `arena_bouts`/`arena_records` later; betting is
  out of scope.
