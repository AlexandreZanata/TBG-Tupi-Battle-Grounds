# Criminality and justice (ECO06)

Decision: [ADR-0041](../decisions/ADR-0041-life-and-justice.md) §7–§10. All values **Proposed**.

## Zones

- **Safe zones** (the capital, protected pads): no player can strike another, except an initiator still in combat who fled into one.
- **Frontier**: everywhere else. PvP is possible; the law weighs every blow.

## Reputation

| Reputation | Becomes it by | Time | Row badge |
|------------|---------------|------|-----------|
| Cidadão (Citizen) | Default; serving out criminal time | — | Neutral |
| Forasteiro (Outsider) | An unprovoked hit on a citizen | 600 s (refreshed by each further unprovoked hit) | Amber |
| Bandido (Bandit) | An unlawful kill | 1800 s, +900 s per further unlawful kill, capped at 7200 s | Red, with notoriety |

Bandit notoriety follows the unlawful kills since the explorer was last a citizen:

| Kills | Notoriety |
|-------|-----------|
| 1 | Procurado |
| 2–3 | Perigoso |
| 4–6 | Criminoso habitual |
| 7+ | Fora da lei |

## Legitimacy

Every landed player hit records an **aggression**: the victim may answer the attacker in self-defense for 30 s.

| Attacker hits… | Lawful? | Effect |
|----------------|---------|--------|
| A citizen who did not strike them first | No | Attacker becomes Outsider; tagged as initiator for 30 s |
| Anyone who struck them in the last 30 s | Yes (self-defense) | Short combat tag only |
| An Outsider or Bandit | Yes (justice) | Short combat tag only |

| Attacker kills… | Effect |
|-----------------|--------|
| A citizen, unlawfully | Attacker becomes Bandit (time and notoriety above) |
| An Outsider or Bandit | A justice kill for the justiceiro's tally |
| Anyone | Victim's PvP deaths +1, aggressions cleared; death never clears a record |

**Initiator combat tag (30 s).**

- The initiator cannot hide in a safe zone (they can still be struck there).
- Disconnecting leaves their body in the world until the tag ends (combat logging).
- Criminal time does not run.

**Serving time.** Criminal time runs down only while the explorer is online, alive, in the frontier and out of combat. Logging off, hiding in the city or fighting freezes it.

## Settlement permissions

Settlement capabilities declare `allowed_reputations` in [`capital.json`](../../content/regions/capital.json). The server refuses the counter; the client shows why.

| Service | Citizen | Outsider | Bandit |
|---------|---------|----------|--------|
| Casa da Montaria (mounts, recovery, gear) | ✓ | ✓ | ✓ |
| Botica (buy, prepare, recovery) | ✓ | ✓ | ✓ |
| Farm | ✓ | ✓ | ✓ |
| Bank | ✓ | ✓ | Withdraw only |
| Resource Market, Ferraria, Armeiro, Artesão de montaria, Player Market | ✓ | ✓ | ✗ |
| Quests (lodge), expeditions | ✓ | ✗ | ✗ |
| Wanted board (lodge) | ✓ | ✓ | ✓ |

## Wanted board

At the explorer lodge, tab *Procurados*:

- Bandits only, ten per page, by notoriety then remaining time;
- each row shows name, notoriety, remaining time, unlawful kills, the region last seen and whether online;
- never a position.

## What players see

- Every row carries a standing byte: reputation, notoriety, initiator tag. Nameplates are colored and titled from it.
- The private life view carries the explorer's own record: reputation, notoriety, remaining time, combat seconds, unlawful kills, justice kills, PvP deaths.
- A citizen's first attack on a citizen asks for confirmation.

Not in scope: private bounties, black markets.

## Code

- Core: [`region/justice.rs`](../../crates/tbg-world-core/src/region/justice.rs), contract [`eco06_justice_contract.rs`](../../crates/tbg-world-core/tests/eco06_justice_contract.rs).
- Permissions: [`content/settlement.rs`](../../crates/tbg-world-core/src/content/settlement.rs), the market, workshop and vault starts in [`runtime/`](../../crates/tbg-world-server/src/runtime).
- Persistence: `criminal_records` (migration 1012), written by the life writer.
