# ADR-0035: Genetic Core, Individual Creatures, Dinosaur Levels and Onboarding

- **Status:** Proposed (owner request of 2026-12-03; targeted checks only, no deployment)
- **Date:** 2026-12-03
- **Extends:** ADR-0024 (Evolution), ADR-0025 (fauna), ADR-0031 (mount experience), ADR-0034 (owned stable). Content catalog revision 14 → 15 (revision 14 is the Explorer City in PR #128).

## Context

Every wild animal of a species had identical stats, and a dinosaur was a coat of a species selected at Casa da Montaria. The owner asked on 2026-12-03 for each wild animal and each owned dinosaur to be an individual: server-generated genes, a level and a permanent identity. The game will later sell, trade and breed these animals. The owner added two rules the same day. A dinosaur has a level of its own besides its Evolution form, and each level costs more experience. There is no level limit, and genes and rarity set how much each stat grows per level.

## Decision

### 1. One canonical implementation (`tbg-world-core::genetics`)

Simulation, server, persistence and client call the same integer functions. `tbg-world-backend`'s creature stats (`content/backend/creatures`) are not read by the game. Only their loot tables are used, so they do not form a second formula.

- **Genes.** `CreatureGenetics { vitality, strength, resistance, agility }` are each a uniform integer in `0..=100`, drawn separately with rejection sampling, so no value is favoured. The genes never change.
- **Quality.** Quality is the mean of the four genes in basis points (0–10,000). It ignores level, experience and equipment.
- **Rarity.** Rarity is derived from quality: Common < 65, Uncommon < 80, Rare < 90, Legendary < 97, Mythic ≥ 97. With four uniform genes the exact odds are 84.0 %, 14.2 %, 1.72 %, 0.13 % and 0.0017 % (about 1 in 58,000). A label never adds stats by itself.
- **Effective stats.** `effective = base × gene multiplier × level multiplier`, rounded half up. HP, natural damage and armor are clamped to 10,000, 1,000 and 300. The walking and running steps stay within 2–100 cm per tick.
- **Gene multiplier.** Each gene places its stat between `min_multiplier_bps` and `max_multiplier_bps` of its profile. Agility is limited to ±10 %, so speed varies conservatively.
- **Per-level growth.** For each level above the reference level, a stat gains `base growth × gene factor + rarity bonus` in basis points. Vitality governs HP, strength damage, resistance armor and agility speed.
- **Level caps.** Wildlife curves cap the level multiplier. The owned-dinosaur curve has no level cap. Its stats stop only at the hard limits above, and speed stops at its own ceiling (115 %).
- **Dinosaur levels.** The level ladder costs `base × (1 + growth × (L − 1))` experience from level L to L + 1. There is no final level; the u32 experience store allows tens of thousands of levels. Evolution forms keep their own experience thresholds.
- **Experience and loot.** Both follow the level only. Experience is `base × (1 + 8 % × (level − reference))`, capped at 3×. The drop chance is `species chance × (1 + 10 % × (level − reference))`, capped at 1.6× and 90 %. A species without a chance gains none.
- **Armor.** Armor applies once, in the plan of every player strike (wildlife, encounter, PvP) and in every creature hit: `kept = damage × 100 / (100 + armor)`, at least 1 HP. The best armor lets a quarter through.

### 2. Seeds

- **Wildlife key.** The server already draws each world seed from `getrandom`. Each region derives a secret 256-bit wildlife key from it with SHA-256 under its own domain tag. The key is stored in the region image and never sent.
- **Birth seed.** A wild lifetime's seed is `SHA-256(key, run, entity id, generation)`. A creature keeps it while it returns home, leaves and re-enters view, or crosses a reconnect or handoff. A new birth gets a new seed.
- **Independent draws.** Level and genes come from separate SHA-256-derived streams. Creature AI keeps its own region RNG, so drawing more or fewer AI numbers never changes a creature's genes or rewards.
- **Stored values.** The individual stores the generated values and `GENERATION_VERSION` (1), not only the seed, so a later algorithm or catalog change never rewrites an animal.

### 3. Content (`content/genetics/genetics.json`, revision 15)

The file holds the profiles, growth curves, rarity thresholds, reward scaling, the owned-dinosaur ladder, the wildlife table by species id and optional level ranges by territory. Region files are untouched. Validation requires every wild species and Alpha to have an entry and every territory override to name a resident. It bounds every multiplier and level. `content/onboarding/onboarding.json` lists the starter dinosaurs, weapons and items (Section 7).

### 4. Wildlife

At birth a creature draws its level from its territory's or species' range and its genes. It then sizes its HP, armor, natural attacks, walk and run steps, experience and drop multiplier. The animal is first inserted with the authored values and resized in the same tick, before any view or combat sees it. Passive animals stay passive: genes never change a temperament. A common animal of a high level never becomes an Alpha. The Alpha is still chosen by the spawn cadence and has its own range. The public `EntityView::level` carries the level, and a defeat event carries the level and the drop multiplier.

### 5. Wire 1.14

- Every `EntityRow` ends with `level: u16`: a creature's level, or the level of the dinosaur the explorer rides. Zero means no level is shown, for example a rider on foot or a farmer.
- The owner's private stable ledger (0x8b) keeps its experience rows and adds `individuals`, one `MountInstanceRow` per owned dinosaur in increasing `instance_id` order. A row carries:
  - the public registry number (the instance id) and the coat ordinal;
  - level, plus the experience earned toward the next level and that level's cost;
  - the four genes, quality and rarity;
  - effective max HP, natural damage, armor and step, and flags for ridden and saddled.
- The values are all computed by the authority; the seed never travels. Genes above 100, rarity above mythic, HP above 10,000, armor above 300 and duplicate instances are refused on both encode and decode.
- `tests/fixtures/v1_14.hex` re-encodes every 1.13 frame. Rows gain one byte each and the ledger gains its individual count. The row-offset and header-pin contracts move by that byte. The ADR-0028 bound now uses `MAX_ACTION + 1`, because wire 1.13 already made codes 10–12 the titans' attacks.

### 6. Owned dinosaurs (`tbg-world-core::region::mount_individual`, `MountGrowth`)

- **Admission.** The server admits a roster of `MountIndividual { instance, genetics, generation_version, saddled }` per coat. `MountGrowth` is built from the catalog and is the only owned-dinosaur stat computation; the simulation, the onboarding receipt and the private ledger all call it.
- **Stats.** The ridden individual's HP, step, natural attack, armor and public level are recomputed on spawn, experience gain, Evolution, swap, mount, dismount and respawn. A level-up raises maximum HP without healing. A swap, a mount and an Evolution keep the share of HP. A respawn restores full HP. Weapon damage never uses the dinosaur's strength.
- **No dinosaur.** An empty roster admits the explorer on foot for good (`Riding::Unmounted`). It walks and uses passages, but cannot mount, has no natural attack and credits no animal experience. Respawns keep it on foot. The server never grants a replacement dinosaur.
- **Bridge.** The simulation still selects mounts by coat, so storage keeps one individual per coat (`mount_instances_one_per_coat`). The identity, the schema and the wire are already per instance. Owning two Raptors needs the simulation to key experience and selection by instance and that index dropped; both are listed under Planned in `docs/gameplay/GENETICS-AND-MOUNT-IDENTITY.md`.
- **Legacy characters.** A character admitted without a roster (development fixtures, catalogs before revision 15) keeps the legacy coat rules.

### 7. Onboarding and starter kit (`migrations/0010-genetic-core.sql`, account API)

- **New accounts.** A new account's character starts with `character_onboarding.state = 'required'`. Its session is valid (`check_session` answers 204), but world admission waits until the explorer is created.
- **`onboard`.** The action takes the session, the character and the chosen human, starter dinosaur and starter weapon. It runs one transaction that:
  - checks every choice against the catalog;
  - stores the human;
  - draws a fresh 32-byte seed from the operating system and the four genes from it;
  - inserts the starter `mount_instances` row with its saddle (`raptor_saddle`);
  - sets the carried and entitled weapons to the starter bow only;
  - marks the onboarding completed with the catalog version.
- **Retries.** Any retry, lost reply or reopened screen returns the stored receipt and never draws again. `onboarding` reads the state and receipt.
- **Permanent human.** The human chosen at onboarding is permanent. The account `appearance` action and the in-game appearance intent are refused once onboarding completes, so cosmetic layers can be added later without replacing the base human.
- **Starters.** The starter dinosaur is offered from `onboarding.json` (today only `starter-mount`, the Raptor). The starter weapon is the new Arco de Explorador (ordinal 6), which reuses the Ipê warbow model and is weaker than it. The default 30-slot bag is the starter bag; no item exists for it.
- **Existing characters.** Characters that existed before migration 0010 are recorded as complete with version 0. At their next login each coat they owned becomes an individual once, with fresh genes (`origin = 'legacy'`). They keep every catalog weapon and may still change appearance, since they chose it at signup.
- **Development credentials.** These have no account onboarding. Like legacy characters, they receive their coats as individuals.

### 8. Storage

`mount_instances` holds the permanent instance id (also the public registry number), owner, origin coat, origin, generation version, four genes, private seed, ownership state (`owned`, `stabled`, `escrowed`, `transferred`), skin, saddle and creation time. An animal in escrow or transfer has no owner. The runtime role may insert and dress animals but never update genes, seed, origin or owner. Experience stays in `mount_experience`, one row per coat, which equals one row per individual under the bridge. `outpost_vaults.entitled` restricts carried and stored weapons per character.

## Consequences

- The ADR-0024, ADR-0025 and ADR-0029 farm contracts now strike until the individual falls and expect the experience of its level. The sector contract counts the habitat's family only, since an individual neighbour can now stand in view. The content contract expects revision 15.
- Clients must embed the revision-15 catalog. The database binding is rebound with the new catalog on install.

## Checks

`cargo test -p tbg-world-core`: the genetics contract (sample of 2,000 births: levels within range, genes and stats within limits, distinct animals, mean gene ≈ 50; reproducible seeds; ladder growth without a cap; gene- and rarity-driven growth; reward and armor bounds) and the updated farm and sector contracts.
