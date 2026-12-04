# Genetics and dinosaur identity

This is the canonical guide to the genetic core. [ADR-0035](../decisions/ADR-0035-genetic-core-and-mount-identity.md) records the decisions, and [GAME-DESIGN](../GAME-DESIGN.md) holds the Proposed values. Each section says what is **implemented** and what is **planned**.

## Concepts

| Concept | What it is | Where |
| --- | --- | --- |
| Species | An archetype: authored base stats, temperament and body | `content/regions/*.json` (`species`), `content/mounts/starter-mount.json` |
| Visual variant | A coat or palette; never a new individual | content keys such as `carnotaurus-forest` |
| Individual | One animal: wild for one lifetime, or owned for good | `region::fauna::Member.individual`, `mount_instances` |
| Seed | A private 256-bit secret the individual was drawn from | region birth key (wild), `mount_instances.seed` (owned) |
| Genetics | Four genes from 0 to 100 that never change | `genetics::CreatureGenetics` |
| Level | Wild: drawn at birth. Owned: follows experience, with no ceiling | `genetics::LevelLadder` |
| Experience | Belongs to the individual | `mount_experience` (one row per coat = per individual today) |
| Evolution | An anatomical form that follows experience; genes stay | `content/mounts/starter-mount.json` `evolution` |
| Equipment | Saddle and armor pieces installed per dinosaur (ECO05, ADR-0040). They add their modifiers once over the genetic stats and never change genes, seed, rarity, experience, identity or species | `mount_equipment` → `item_instances` |
| Effective stats | What simulation and combat use | `genetics::effective_stats` |

## Generating an individual (implemented)

1. **Seed.**
   - **Wild:** `SHA-256(region key, run, entity id, generation)`. The region key derives from the server's secret world seed, which is drawn with `getrandom`.
   - **Owned:** 32 bytes straight from the operating system (`persistence::roster::birth_seed`).
   - The client never sends a seed, gene, level or rarity, and never receives a seed.
2. **Streams.** Level and genes come from separate SHA-256-derived streams (`genetics::Stream`, domains `Level` and `Genetics`). Creature AI uses the region RNG and cannot shift them.
3. **Genes.** Each gene is drawn on its own, uniformly from 0 to 100 by rejection sampling (`roll_genetics`). No single rarity roll decides them.
4. **Level.** Wild animals draw their level from their territory's range or their species' range (`roll_level`, uniform or weighted). An owned dinosaur starts at level 1 and its level follows its experience.
5. **Storage.** The generated values and `GENERATION_VERSION` are stored, so a later algorithm or catalog change never reinterprets an animal.

A wild creature keeps its individual while it returns home, leaves and re-enters a viewer's view, survives a reconnect, or crosses a handoff (`TerritoryImage` carries it). A death followed by a respawn is a new individual. Rerolling by any other route is impossible because every draw is bound to the lifetime's handle.

## Calculating stats (implemented)

```text
effective = base × gene multiplier × level multiplier       (integer basis points, half-up)
gene multiplier  = profile.min + (profile.max − profile.min) × gene / 100
level multiplier = 1 + (level − reference) × per-level growth
per-level growth = curve.base × gene growth factor(gene) + rarity bonus
```

| Stat | Governing gene | Hard limit |
| --- | --- | --- |
| HP | Vitality | 10,000 |
| Natural damage | Strength | 1,000 |
| Armor | Resistance | 300 |
| Speed | Agility | 2–100 cm/tick, plus the curve's speed ceiling |

`effective_stats` is the only implementation. Wildlife uses it through `Species::individual`, and owned dinosaurs through `MountGrowth::preview`. The server's onboarding receipt and private ledger use `MountGrowth` too. The client only displays the ledger and predicts with the step it contains.

**Armor** keeps `damage × 100 / (100 + armor)` of a hit and never less than 1 HP. It applies once, in the plan of every player strike (wildlife, encounter, PvP, shots) and in every creature hit. A dinosaur's strength changes its natural attack, never the rider's weapon.

## Rarity (implemented)

Quality is the mean gene, from 0 to 100 %. With four uniform genes the exact odds are:

| Quality | Rarity | Share of births |
| --- | --- | ---: |
| < 65 | Common | 84.0 % |
| 65–79.9 | Uncommon | 14.2 % |
| 80–89.9 | Rare | 1.72 % |
| 90–96.9 | Legendary | 0.13 % |
| ≥ 97 | Mythic | 0.0017 % |

Rarity is a label and adds no stats by itself. Each rarity adds a small per-level growth bonus, so a rarer animal grows faster as it levels. A level-1 animal with great genes can be weaker than a level-20 animal with poor genes. Cosmetic rarity of skins and items is separate.

## Registering a species (implemented)

1. Author the species in its region file (`species` with `max_hp`, `experience`, `attack`, `step_cm`, …).
2. Add it under `wildlife` in `content/genetics/genetics.json` with:
   - `reference_level`, the level where the authored stats apply;
   - `levels`, a range of the form `{"kind":"uniform","minimum":…,"maximum":…}` or `{"kind":"weighted","levels":[[level,weight],…]}`;
   - optionally `defense`, `profile` and `curve` (the defaults are `wildlife_standard`).
3. To change the range in one territory, add `territories.<territory>.<species>`.
4. Run `scripts/refresh-content-catalog.py`. Validation refuses a species without an entry, an override that names no resident, ranges above level 999, and multipliers outside their bounds.

Alphas have their own entry and are still chosen by the spawn cadence; a common animal of a high level never becomes an Alpha. Temperament never depends on genes.

## Defining genetics profiles and growth curves (implemented)

- `profiles.<name>` gives every gene a `{min_multiplier_bps, max_multiplier_bps}` range. Agility is limited to ±10 %.
- `curves.<name>` holds:
  - `base_bps_per_level` (hp, damage, defense, speed);
  - `gene_growth`, which scales those per-level gains by the governing gene;
  - `rarity_bonus_bps_per_level` (five values, non-decreasing);
  - `min_multiplier_bps`, which applies below the reference level;
  - an optional `max_multiplier_bps` (wildlife caps; owned dinosaurs have none);
  - `speed_max_multiplier_bps`.
- `mounts` names the owned-dinosaur profile and curve, the experience `ladder` and the base `defense`.

## Experience and loot (implemented)

- **Experience.** A wild defeat grants `species experience × (1 + 8 % × (level − reference))`, capped at 3×, and only once, because HP crosses zero once. Genes never add experience.
- **Owned dinosaur levels.** Going from level L to L + 1 costs `60 × (1 + 25 % × (L − 1))` experience. There is no last level.
- **Explorers without a dinosaur** earn no animal experience.
- **Drop chance.** The level scales only the chance that anything drops: `species chance × (1 + 10 % × (level − reference))`, capped at 1.6× and 90 %. A species with no chance never gains one.
- **Loot tables.** Item choice, quantity and guaranteed entries come from the loot tables unchanged. An entry with `min_creature_level` is skipped below that level, so a capybara of any level never rolls an item reserved for a T-Rex.
- **Loot roll identity.** The roll is keyed by the defeat's `(run, ordinal)` and never repeats on a persistence retry.

## Persisting a dinosaur (implemented)

- `mount_instances` holds:
  - `instance_id`, the permanent `MountInstanceId` and public registry number;
  - the owner (null only in escrow or transfer);
  - `mount_content_id` (the origin coat), `origin` (`starter`, `legacy`, `grant`) and `generation_version`;
  - the four genes and the private `seed`;
  - `ownership` (`owned`, `stabled`, `escrowed`, `transferred`);
  - `skin_id`, `saddle_item_id` (empty since ECO05: saddles are installed instances in `mount_equipment`) and `created_at`.
- The runtime role may insert rows and change skin or saddle. Genes, seed, origin and owner are immutable to it.
- **Gear (ECO05).** Installed pieces add their modifiers once after species, genes, level and Evolution, then the hard limits (`with_gear`). Equipping, upgrading, wearing or repairing a piece never changes the individual's genes, seed, quality, rarity, experience, identity or species.
- Login loads the owner's `owned`/`stabled` rows into the simulation's roster. The private ledger (wire 1.14) sends every individual with authority-computed level, progress, genes, quality, rarity and stats.

## An explorer without a dinosaur (implemented)

An empty roster admits the explorer on foot (`Riding::Unmounted`). Login, respawn, walking and passages work. Melee needs a mount and ranged weapons work. The server never grants a replacement Raptor.

## Planned

- **Two animals of one coat (for example two Raptors).**
  - Key `Character` experience and Mount Stable selection by instance instead of by coat.
  - Move experience from `mount_experience` to `mount_instances`.
  - Drop the `mount_instances_one_per_coat` index.
  - Select by `instance_id` on the wire. The ledger already lists instances.
- **Selling and transferring.** A transfer moves the same `instance_id` to the new owner: its genes, experience, level, Evolution and origin go with it, and the buyer never receives a copy. Planned steps:
  1. Set `ownership = 'escrowed'` and `owner_character_id = NULL` inside the marketplace transaction.
  2. On settlement, set the new owner and `ownership = 'owned'`.
  3. Write an append-only ownership history row.
  4. Decide which equipment travels with the animal. Today installed gear stays on the instance (`mount_equipment` is keyed by `instance_id`).
- **Merchant NPC sale.** The same escrow path, with the NPC as buyer.
- **Marketplace integration.** A listing references `instance_id` and shows the public projection (species, level, rarity, quality). It never shows the seed.
- **Breeding, lineages and capture** will add new origins (`bred`, `captured`) and parent references. Genes stay immutable per individual.
- **Human progression** for explorers on foot or without animals is a separate track and does not exist yet.
- **Wild attribute inspection** (genes) is not sent yet. Viewers see name, level, HP and the Alpha crown.
- **Colossal World Bosses** need their own HP model above the 10,000 wire limit.

## Reset or migration

Migration 0010 is additive and applies with `tbg-world-server migrate`:

- existing characters become `completed` (version 0);
- their coats become individuals at their next login;
- their weapons stay entitled.

No data is removed.

A **destructive reset** of characters and dinosaurs is never automatic. If the owner authorizes one for a named environment:

1. Identify the host and database (`SELECT current_database(), inet_server_addr()`) and confirm it is the intended environment.
2. Take and verify a backup: `pg_dump -Fc` and `pg_restore --list`.
3. List exactly what would be removed: characters, accounts, onboarding, mount instances and experience, vaults, economy rows. Ask for written approval of that list.
4. Only then run the reset inside one transaction, and restart the authority so the simulation holds no stale residents.

Code, assets, administration data and other systems are never part of a reset.
