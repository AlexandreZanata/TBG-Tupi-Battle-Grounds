# ADR-0063: Safe Explorer City, Mixed Areas Policy, Complete Justice Statuses, and Server-Defined Nameplate Colors

- **Status:** Proposed. Requested by the owner on 2026-12-06 (Frontier Expansion Stage 4).
- **Date:** 2026-12-06
- **Contracts:** [C012](../contracts/C012-combat-and-life-cycle.md), [C021](../contracts/C021-territories-and-pvp.md), [C007](../contracts/C007-wire-protocol.md), [C016](../contracts/C016-economy-and-settlement.md).
- **Extends:** [ADR-0041](ADR-0041-life-and-justice.md) (life and justice), [ADR-0057](ADR-0057-lawless-frontier.md) (Lawless Frontier risk tiers). Wire `1.30 -> 1.31`, backend migration `1019`.

## Context

After ADR-0041 and ADR-0057, the world already divided regions into Green, Yellow, and Red risk tiers and marked Explorer City (`capital`) as 100% Green, while criminality only modeled three reputations (`Citizen`, `Outsider`, `Bandit`). The owner asked for:

1. All of Explorer City to be a safe zone (`C021-I05`).
2. An explicit policy for **Mixed Areas** ("áreas mistas").
3. Complete justice statuses (**Citizen / Cidadão**, **Vigilante / Justiceiro**, **Outsider / Forasteiro**, **Fugitive / Foragido**, **Bandit / Bandido** with notoriety tiers).
4. Player nameplate colors by status **defined by the server**, so the authority owns both each explorer's live status and the canonical RGB color mapping rendered by every client.

## Decision

### 1. Safe Explorer City and Zone Policy (Proposed)

The spatial risk tier `RegionDefinition::risk_tier(position)` remains the single authoritative source (`C021-I01`, `C021-I05`):

| Risk Tier | Name (PT-BR / EN) | PvP & Crime Policy |
| --- | --- | --- |
| `RiskTier::Green` | Zona Segura / Safe Zone | 100% of Explorer City (`capital`) and portal arrival sanctuaries. No player attack may originate here; combat-tagged players cannot use region portals to escape into Explorer City; zero PvP loot drop; criminal sentences pause here so offenders cannot wait out penalties safely. |
| `RiskTier::Yellow` | Área Mista / Mixed Area | PvP is allowed and governed by the justice system. Self-defense (`30 s`) applies; unprovoked strikes against lawful explorers make an `Outsider`; unlawful kills escalate to `Fugitive` then `Bandit`; lawful takedowns of criminals grant `Vigilante`; bounded resource loot applies (`ADR-0057`). |
| `RiskTier::Red` | Terras Sem Lei / Lawless Lands | Free PvP with zero crime penalties (`10 s` combat tag `LAWLESS_COMBAT_TAG_TICKS`, high-stakes physical loot bags per `ADR-0057`). |

### 2. Complete Justice Statuses (Proposed)

`Reputation` in `tbg-world-core::region::justice` defines five mutually exclusive standings:

| Wire Code | Reputation | PT-BR / EN | Class | Proposed Trigger & Duration |
| --- | --- | --- | --- | --- |
| `0` | `Citizen` | Cidadão / Citizen | Lawful | Default standing; zero timer. |
| `1` | `Vigilante` | Justiceiro / Vigilante | Lawful | Awarded when a lawful explorer (`Citizen` or `Vigilante`) lands a lawful killing blow on a criminal (`Outsider`, `Fugitive`, `Bandit`) outside Red Lawless zones. Lasts `1800 s` (`VIGILANTE_TICKS`, Proposed), refreshed on each criminal takedown; decays online while alive and out of combat (including inside Green zones). Attacking a `Vigilante` unprovoked is a crime identical to attacking a `Citizen`; committing an unprovoked assault immediately revokes `Vigilante`. |
| `2` | `Outsider` | Forasteiro / Outsider | Criminal | Unprovoked hit on a lawful explorer (`Citizen` or `Vigilante`) in a Mixed Area. Lasts `600 s` (`OUTSIDER_TICKS`, Proposed) with `30 s` initiator combat tag (`INITIATOR_TAG_TICKS`). Barred from citizen-only services. |
| `3` | `Fugitive` | Foragido / Fugitive | Criminal (Wanted) | Earned on either (a) a first unlawful kill in a streak (`streak_kills == 1`), or (b) a combat-tagged `Outsider` fleeing into a Green protected sanctuary. Lasts `1200 s` (`FUGITIVE_TICKS`, Proposed). Listed on the Wanted Board (`notoriety = 0`), barred from commercial counters restricted to `["citizen", "outsider"]`, and barred from vault deposits. |
| `4` | `Bandit` | Bandido / Bandit | Criminal (Wanted) | Earned on repeat unlawful kills (`streak_kills >= 2`, or any unlawful kill while already `Fugitive`). Starts at `1800 s` (`BANDIT_TICKS`, Proposed), `+900 s` per further unlawful kill up to `7200 s` (`BANDIT_CAP_TICKS`). Carries notoriety tiers `1..=4`: `Procurado` (2 kills), `Perigoso` (3–4), `Criminoso habitual` (5–6), `Fora da lei` (7+). Listed on the Wanted Board and barred from restricted counters and vault deposits. |

- Criminal time (`Outsider`, `Fugitive`, `Bandit`) runs down only while the explorer is online, alive, out of combat, and outside Green protected zones.
- Settlement capability permissions (`ServiceCapability::admits`) treat `Vigilante` as lawful wherever `Citizen` is admitted, and exclude `Fugitive` and `Bandit` from restricted counters without duplicating authored JSON lists.

### 3. Server-Defined Nameplate Colors (Proposed)

- The authority defines the canonical sRGB palette `Reputation::DEFAULT_NAMEPLATE_RGB` (`[[u8; 3]; 5]` indexed by `Reputation::wire_code()`):
  - `Citizen`: `[140, 209, 133]` (`#8CD185`, calm green)
  - `Vigilante`: `[92, 200, 255]` (`#5CC8FF`, sky blue)
  - `Outsider`: `[245, 179, 76]` (`#F5B34C`, warm amber)
  - `Fugitive`: `[242, 116, 53]` (`#F27435`, fiery orange)
  - `Bandit`: `[242, 82, 68]` (`#F25244`, crimson red)
- The server delivers `nameplate_colors: [[u8; 3]; 5]` once per session in `Welcome` (`15` bytes at handshake, zero bytes per tick), and clients render every explorer's floating nameplate (including Citizens and Vigilantes), HUD reputation badge, and Wanted Board status tint directly from the server-supplied palette.

### 4. Wire `1.31` and Migration `1019`

- **`EntityRow.standing: u8`** preserves its 1-byte footprint (zero per-row growth, keeping `S2` snapshot capacity untouched):
  - Bits `0..=4` (`STANDING_STATUS_MASK = 0x1f`) pack the 8 mutually exclusive `(Reputation, notoriety)` states: `0` = Citizen, `1` = Vigilante, `2` = Outsider, `3` = Fugitive, `4..=7` = Bandit notoriety `1..=4`. Codes `8..=31` are rejected (`WireError::InvalidOrdinal`).
  - Bit `5` (`STANDING_INITIATOR`) remains the combat-initiator flag.
  - Bits `6..=7` (`STANDING_CARGO_SHIFT = 6`) remain the 2-bit mount cargo visual tier (`ADR-0057`).
- **`Welcome`** appends `nameplate_colors: [[u8; 3]; 5]`.
- **`Record.reputation`** accepts `0..=4` (`notoriety` `1..=4` only when `reputation == 4`, `0` otherwise).
- **`WantedRow.notoriety`** accepts `0..=4` (`0` = Fugitive, `1..=4` = Bandit notoriety tiers).
- **Backend migration `1019-justice-statuses.sql`** expands `criminal_records.reputation` check constraint to `('citizen', 'vigilante', 'outsider', 'fugitive', 'bandit')` and updates the `criminal_records_wanted` partial index to `WHERE reputation IN ('fugitive', 'bandit')`.

## Consequences

- Zero bytes added to `EntityRow` or hot-path `Snapshot` frames; crowded 256-player p99 latency stays unchanged.
- All five statuses persist cleanly across restarts in PostgreSQL and surface consistently across nameplates, HUD badges, Wanted Board, and counter access checks.
- All timers, notoriety kill thresholds, and RGB values remain `Proposed` until measured in owner playtests.
