# TBG Origins — Game Design Proposed Additions (ADR-0030)

This file tracks **Proposed** gameplay rules and tuning parameters introduced alongside Origins architectural decisions until promoted into full canon.

## Proposed — Living Skies (ADR-0053)

- **World time.** One real 90-minute cycle represents a 24-hour virtual day. The world clock advances without players and through server downtime. An eight-day virtual lunar cycle drives future night presentation.
- **Regional weather.** Explorer City, Outer Forest, River Basin and Ancient Highlands share one moving weather field with different local climates. The initial authoring uses ten-minute weather windows and 90-second transitions, with cloud, rain, fog, wind, storm and wetness expressed as concurrent intensities.
- **Environmental scope.** Clock and climate drive the presentation of the world and its decorative fauna. Climate leaves combat, creature availability, economy and PvP under their established rules. [Living Skies contract](contracts/C029-living-skies.md)

## Proposed — Lunar Frontier (ADR-0054)

- **Lunar calendar.** One lunar cycle lasts eight virtual days, or 12 real hours at the initial rate. The durable celestial seed determines the starting phase. New Moon has no directional contribution. The configured maximum is 780 rendered lux, attenuated by phase, elevation and weather. The lunar shadow threshold is 140 rendered lux.
- **Civic lighting.** Existing exterior lamps and hearths fade in around dusk and out around dawn. The initial Low, Medium, High and Ultra artificial light budgets are 4, 8, 12 and 24 point lights. Their shadow budgets are 0, 0, 1 and 2 respectively.
- **Expedition equipment.** Proposed portable lights use individual ownership, physical slots and real-time fuel. The initial useful ranges and full fuel times are 8 m / 15 min for an Explorer Torch, 12 m / 30 min for a resin torch, 10 m / 45 min for a clay lamp, 14 m / 60 min for a belt lantern, 18 m / 90 min for a saddle lantern, and 22 m / 30 min for a campfire. Portable lights extinguish when their owner leaves the world. Stationary campfires expire during downtime. [Lunar Frontier contract](contracts/C030-lunar-frontier.md)

## Proposed — Hunter's Bag Arsenal (ADR-0030)

Players carry weapons inside their equipped Hunter's Bag (1 equipped weapon slot active at a time; bags determine inventory capacity) and switch weapons authoritatively via `IntentKind::SelectWeapon`:

| Weapon ID | Key | Display Name | Damage (HP) | Range (cm) | Cooldown (ticks) | Reload (ticks) | Shot Profile |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| `0` | `besta-tupi` | Besta Tupi | 8 | 1200 (12.0 m) | 28 (1.40 s) | 18 (0.90 s) | Single crossbow bolt (28 m/s) |
| `1` | `bacamarte-silex` | Bacamarte de Silex | 15 | 780 (7.8 m) | 34 (1.70 s) | 24 (1.20 s) | 4-pellet black-powder blast (34 m/s) + flash & smoke |
| `2` | `carabina-explorador` | Carabina de Explorador | 11 | 1650 (16.5 m) | 30 (1.50 s) | 20 (1.00 s) | Precision brass slug (44 m/s) + flash & smoke |

### Proposed — Hunter's Bag Tiers

- `bag_hunter_satchel` (`Bolsa de Cacador`): **6** inventory slots (starter test tier).
- `bag_explorer_pack` (`Mochila de Explorador`): **12** inventory slots (expanded frontier pack, unlocked for testing).

## Proposed — Casa da Montaria Stable Mounts (ADR-0030)

Inside the `capital` Explorer Outpost `stable` zone (`[920..2180, -1520..-860] cm`), players may swap mounts authoritatively via `IntentKind::SelectMount`. All 7 playable mounts are unlocked for testing; `starter-mount` retains its Evolution progression while Carnotaurus and Ankylosaurus variants use their family stats:

| Public Ordinal | Key | Family | Step (cm/tick) | Footprint Half-Extent (cm) | Max HP |
| ---: | --- | --- | ---: | ---: | ---: |
| `2..4` | `starter-mount` (+ Evolution forms) | Raptor | 15 (3.0 m/s) | 40 / 46 / 52 | 100 / 130 / 160 |
| `11..13` | `carnotaurus-{forest,crimson,obsidian}` | Carnotaurus | 14 (2.8 m/s) | 48 | 145 |
| `14..16` | `ankylosaurus-{moss,iron,ember}` | Ankylosaurus | 11 (2.2 m/s) | 54 | 185 |
| `39..41` | `parasaurolophus` (+ Evolution forms) | Parasaurolophus | 14 (2.8 m/s) | 44 / 50 / 56 | 108 / 140 / 173 |
| `42..44` | `triceratops` (+ Evolution forms) | Triceratops | 13 (2.6 m/s) | 48 / 54 / 60 | 115 / 150 / 184 |

**Proposed (ADR-0049):** the Parasaurolophus (natural damage 10, defense 5) and the Triceratops (natural damage 9, defense 6) evolve along their own lines at 100 and 300 experience; the other species keep the shared natural attack (10) and defense (4).

## Proposed — Experience of each mount (ADR-0031)

Owner rule of 2026-12-02: experience belongs to the dinosaur that earned it. It is no longer one value shared by all mounts of a character.

- Every mount a character can select at Casa da Montaria has its own experience, starting at **0**. Defeating a creature adds its experience to the **selected** mount only.
- Experience earned on foot goes to the mount the rider climbed down from: the selected mount keeps earning while it waits parked.
- Swapping at Casa da Montaria leaves the previous mount's experience with that mount and takes up what the chosen mount earned before. Choosing the mount already selected changes nothing.
- The starter Raptor's Evolution form follows the starter's own experience. Experience earned on a Carnotaurus or an Ankylosaurus never evolves the Raptor, and those mounts have no Evolution forms yet. **Proposed (ADR-0049):** the Parasaurolophus and the Triceratops follow their own forms with their own experience.
- The experience a character held before this rule belongs to its `starter-mount`.
- The player sees the selected mount's experience in the unit frame (`Snapshot::self_experience`). A login starts on the starter mount; the other mounts keep their experience at the stable.
- **Proposed (ADR-0032, wire 1.12):** Casa da Montaria shows every own mount's experience on its card, and the starter card also names the Evolution form that experience has reached. The values come from a private stable ledger the server sends to the owner only; other players never receive it.

## Proposed — Individual genetics, wildlife levels and dinosaur levels (ADR-0035)

Every wild animal and every owned dinosaur is an individual. The server draws four genes from 0 to 100: Vitality, Strength, Resistance and Agility. A gene places its stat inside the species' range and never changes.

- **Rarity.** Genetic Quality is the mean of the four genes. It maps to a rarity: Common under 65, Uncommon under 80, Rare under 90, Legendary under 97 and Mythic from 97. The resulting odds are about 84 / 14.2 / 1.7 / 0.13 / 0.0017 %. Rarity never adds stats by itself.
- **Wild levels.** Wild animals are born at a level drawn from their species' or territory's range in `content/genetics/genetics.json`: juvenile capybara 1–3, capybara 2–5, toxodon 3–7 (3–5 in the meadow), terror bird 6–10, irritator 8–12, megatherium 10–14, Alphas higher, Brontosaurus about 20 and Rex about 24.
- **Wild stats.** The authored stats apply at the species' reference level. Each level above it adds about 6 % HP, 4 % natural damage and 3 % armor, scaled by the governing gene and the rarity, and capped at 3×. Speed only follows the gene, at ±5 %.
- **Rewards.** Experience grows 8 % per level above the reference, up to 3×. The ground-drop chance grows 10 % per level, up to 1.6× and never above 90 %. Item selection, quantities and guaranteed entries are unchanged.
- **Armor.** Armor keeps `damage × 100 / (100 + armor)` of a hit, never less than 1 HP. Wild armor ranges from 0 for capybaras to 20 for the Brontosaurus.
- **Dinosaur levels.** Owned dinosaurs have a level besides their Evolution form. Going from level L to L + 1 costs `60 × (1 + 25 % × (L − 1))` experience: 60 for the first level, 195 at level 10 and 1,545 at level 100. There is no level limit.
- **Dinosaur growth.** Each level adds 3 % HP, 2 % natural damage, 2 % armor and 0.1 % speed. The gene scales each of these from half to one and a half times. Rarity adds 0 / 0.25 / 0.5 / 1 / 1.5 % per level. Stats stop only at 10,000 HP, 1,000 damage and 300 armor, and speed stops at 115 %.

## Proposed — Onboarding, permanent explorer and owned dinosaurs (ADR-0035)

- **Onboarding.** A new account creates its explorer once: one of the three humans (Explorador, Soldado, Aventureira), a starter dinosaur from `content/onboarding/onboarding.json` and a starter weapon. Confirming grants the dinosaur at level 1 with genes drawn once by the server, the saddle fitted to its species, the weapon as the only owned weapon and the default 30-slot bag. No money is granted.
- **Three Paths of the Frontier (ADR-0049, Proposed).** Three species and three weapons make nine combinations with no classes or hidden bonuses:

  | Starter dinosaur | HP | Natural damage | Defense | Speed |
  |---|---:|---:|---:|---|
  | Raptor | 100 | 10 | 4 | 3.0 m/s (15 cm/tick) |
  | Parasaurolophus | 108 | 10 | 5 | 2.8 m/s (14 cm/tick) |
  | Triceratops | 115 | 9 | 6 | 2.6 m/s (13 cm/tick) |

  | Starter weapon | Damage | Range | Cooldown | Reload |
  |---|---:|---:|---:|---:|
  | Arco de Explorador | 8 | 11.5 m | 24 ticks (1.2 s) | 16 ticks |
  | Besta de Aprendiz | 10 | 11.0 m | 30 ticks (1.5 s) | 20 ticks |
  | Bacamarte de Aprendiz | 12 per shot | 7.5 m | 36 ticks (1.8 s) | 26 ticks |

  All three deal 6.67 HP/s, are bound on pickup with 1,200 durability and a free basic repair. The apprentice crossbow is 1 m shorter than the Besta Tupi and the apprentice blunderbuss is weaker than the Bacamarte de Sílex, so the craftable weapons stay worth making.
- **Permanence.** The human is permanent once onboarding completes. The three humans have no combat differences.
- **Identity.** Each owned dinosaur is an individual with a permanent registry number. Evolution, coats, saddles and future owners never change its genes or identity.
- **Without a dinosaur.** An explorer who owns no dinosaur plays on foot: it walks, uses passages and fights with ranged weapons, and its defeats grant no animal experience. The server never replaces a missing dinosaur.
- **Characters from before this rule** keep everything. Their coats become individuals once, at their next login.

## Proposed — Living Identity replication (ADR-0047)

- **Permanent custom look.** A new explorer records its custom look with its starters; an existing explorer may record one once, changing nothing else it owns. The look never changes gameplay (C011-I07) and, once recorded, replaces the legacy human for good.
- **Appearance notices.** A client receives each custom look in its view once per entity and revision, at most **eight appearance notices per session per tick**, oldest sighting first; the rest follow on later ticks (**Proposed**, C006-I08).

## Proposed — Authoritative Space Blocking & Multi-Ring Dismount (MOTION08–MOTION10)

- **Body separation margin (`BODY_MARGIN_CM`)**: `4 cm` minimum horizontal clearance between blocking body colliders (`MountedPlayer`, `OnFootPlayer`, `ParkedMount`, `FarmCreature`, `HostileCreature`). `DecorativeEntity` never blocks.
- **Sweep-and-Slide**: Deterministic integer displacement tries full step -> tangential circular slide (`82%` speed) -> axis-aligned slide, guaranteeing zero penetration, zero tunneling, and zero jitter.
- **Anti-blocking safeguards**: Passage triggers, arrival spawn pads, Casa da Montaria yard, and disconnected characters in disconnect grace never deadlock live player movement.
- **Multi-ring dismount landing**: Evaluates 8 deterministic directions across two rings (`dismount_offset_cm` and `dismount_offset_cm + 55 cm`), requiring both static walkability and `point_clear_of_bodies` so a dismounting rider never lands inside another player, mount, creature, or obstacle.

## Proposed — Dynamic Body Contact (MOTION11, ADR-0044)

Replaces MOTION08 circles between living bodies when `content/physics/bodies.json` sets `contact.mode` to `dynamic`. `legacy` (or no physics entry) restores MOTION08–09 exactly. All values are experimental (**Proposed**).

- **Contact volumes.** Every living body is one to three capsules along its facing, measured offline from its model. Examples:
  - Explorer on foot: a 20 cm circle.
  - Adult Raptor: torso r 29 cm plus head.
  - Toxodon: torso r 57 cm, 156 cm long, plus head.
  - Tyrannosaurus Rex: three capsules including the tail.
- **Mass and mobility.** Mass in kg, mobility, resistance and friction in ‰, and a per-tick push cap. Examples:

  | Body | Mass | Mobility / resistance / friction | Push cap |
  |---|---|---|---|
  | Explorer on foot | 80 kg | 1000 / 200 / 300 ‰ | 4 cm |
  | Starter Raptor (young / adult / alpha) | 250 / 380 / 550 kg | 1000 / 300 / 250 ‰ | 6 cm |
  | Capybara | 50 kg | | |
  | Toxodon | 1,100 kg | | |
  | Tyrannosaurus Rex | 7,000 kg | 500 / 700 / 400 ‰ | 3 cm |
  | Ancestral Brontosaurus | 15,000 kg | | 2 cm |
  | Service NPC | 75–85 kg | 300 ‰ mobility | |

  A ridden mount adds the rider's 80 kg. A parked mount is anchored (0 % mobility), so nobody can drag someone else's mount away. Mass never decreases with Evolution, and genes never change any of these values.
- **Solver.**
  - Broad-phase cell 256 cm.
  - 3 iterations with early exit, 2 cm skin.
  - Push boost up to 3× by mass ratio.
  - No bounce, sliding allowed, never through walls, never through bodies.
  - A yielding body pressing into another slides along its surface at up to 82 % of its step, so walkers sidestep each other and round a parked mount as they did under MOTION08.
  - Fauna still steer around bodies, measured on contact volumes.
- **Pushing is not combat.** A push never damages, never counts as an attack or a crime, never changes facing and never sends anyone through a passage.
- **Service NPCs** may be nudged up to 60 cm off their work path and recover 2 cm per tick.
- **Chokepoints.** Explorers stay ghosts in passages, the stable yard and arrival pads, so nobody can block them.
- **Reach is unchanged.** An attack also reaches a body pressed against its own contact volume when the gap between the volumes is within its range. A charge hits whatever its body runs into.
- **Visible weight.** Stat panels show the same profile masses the contact pass uses, so a player can see who will push whom. Weight is display only and never feeds combat, Energy, the shop or rewards.
  - The target plate shows a creature's weight. For a followed explorer, it shows the weight of the whole set.
  - The dinosaur attributes panel (K) shows the form's weight and its weight with the rider.
  - The crest shows the explorer's own 80 kg and, while riding, the weight of the set with the mount.
  - Every individual of a form weighs the same; genes and rarity never change weight.

## Proposed — Dual Mounted Combat & Auto-Farm (ADR-0030)

- **Simultaneous Mounted Dual Attack (`EntityAction::DualAttack = 8`)**: When mounted and issuing an attack (`AttackKind::Ranged`) against a target inside melee bite reach (`attack.range_cm`) while both mount melee (`Vitals::next_melee`) and equipped ranged weapon (`Vitals::next_attack`) cooldowns are ready, the authoritative server executes both hits simultaneously (`melee.damage_hp + weapon.damage_hp`) and broadcasts `EntityAction::DualAttack` (`action_seq` incremented once). Independent cooldowns (`next_melee` vs `next_attack`) allow the mount to bite (`EntityAction::Strike`) inside melee reach while the ranged weapon is reloading, and fire `EntityAction::Shoot` outside melee reach or while dismounted. Explicit `AttackKind::Melee` (`KeyE`) remains melee-only.
- **Auto-Farm Species Panel (`game/autofarm/`)**: Scans nearby living wild/farm species within **28 m**, sorts unique species by nearest distance (up to 4 cards), and displays species 3D portraits directly above the bottom-left Hunter's Bag button (`left: 16 px, bottom: 102 px` when Bag closed; `left: 448 px, bottom: 102 px` when Bag open). Selecting a species locks `Orders` into continuous autonomous hunt inside the active `28 m` anchor radius (`melee_brawl = true` to close into simultaneous `DualAttack` melee + firearm range). Manual movement/combat keys (`WASD`, arrows, right-click move, `Esc`) or clicking `[X]` cancels Auto-Farm cleanly.

## Proposed — Game Audio Mix, Spatial Cutoff & Bilingual i18n (`pt-BR` / `en-US`)

- **Default mixer buses (`SettingsState`)**: `master_volume = 0.85` (85%), `ambient_volume = 0.65` (65%), `sfx_volume = 0.90` (90%), `voice_volume = 0.95` (95%), `muted = false`, `periodic_barks = true`.
- **Ambient loop & ducking**: Region-driven prehistoric stereo ambient loops (`capital`: `outpost_prehistoric.ogg` ~-21.0 LUFS; `outer-forest`: `forest_creepy.ogg` ~-20.5 LUFS) with a **2.0 s** smooth region crossfade and ambient voice ducking toward **55%** gain whenever character speech plays.
- **Spatial audio & wildlife**: **28 m** maximum hearing cutoff with quadratic distance rolloff and bounded stereo pan `[-0.85, 0.85]`; living nearby creatures (`<= 24 m`) emit sparse wildlife `call` cues every `10–22 s` alongside rising-edge attack, dual-attack, weapon shot, reload, and defeat SFX.
- **Bilingual i18n & periodic character barks**: Full UI localization (`pt-BR` and `en-US`) defaulting to `Auto` OS/browser locale detection (`TBG_LANG`, POSIX `LC_*`/`LANG`, Windows `GetUserDefaultLocaleName`, Web `navigator.language`) with live switching via the `[O]` / `KeyO` Settings modal; `explorer_default` voices play `idle` lines every `35–65 s` (when `periodic_barks` is enabled), event barks on cooldown (`combat >= 14 s`, `victory >= 10 s`, `mount >= 8 s`, `hurt >= 10 s`), and an immediate `greeting` on explicit locale change.

## Riding and walking on foot (Proposed, ADR-0027)

- **Dismount.** Press F while riding: the rider climbs down in **1.1 s** and lands **0.85 m** to the raptor's left; the raptor waits where it stood.
- **On foot.** The rider walks at **2.2 m/s** with a small footprint. On foot it cannot strike and passages do not take it; animals can still attack it.
- **Mount.** Press F on foot within **3 m** of your own raptor (or press F farther away to walk back to it): the rider climbs up in **1.4 s** and rides on where the raptor stood, in its current form.
- A respawn always starts mounted; leaving the region takes the raptor along.

## Backend economy and authority rules (Proposed)

- **Tupi Coins (ADR-0036).** The game's one currency is Tupi Coins (TC, internal key `reward_token`): integer, initial balance 0, no real-money value. Only enabled server sources mint (today the forest-encounter reward of 1 TC); per-event caps are 1,000 (creature, quest) and 100,000 (World Boss, budgeted) TC, with quests and World Boss disabled until approved. Merchant treasuries are funded only by `merchant_funding` (20,000 TC per event: the catalog seed and explicit operator funding); merchant purchases from players never mint (**Proposed**). See `docs/economy/TUPI-COINS.md`.
- **Resource Market (ECO02, ADR-0037).** Davi at `resource_market` trades the twelve frontier resources with finite shared stock and a 5,000 TC opening treasury. Prices are per unit: the merchant pays at most an item's `base_value` and charges at least it (wood 2/6, plant fiber 1/5, capybara pelt 4/11, animal bone 3/9, toxodon hide 9/22, terror bird feather 11/27, talon 16/39, irritator scute 5/12, megatherium hide 7/17, oxbow alpha tooth 22/54, highland alpha claw 27/68, rare fossil 55/135 TC; buy/sell). Barters: 1 wood → 1 plant fiber; 3 plant fiber → 2 wood; 3 capybara pelts → 1 toxodon hide; 2 megatherium hides → 1 terror bird feather. Opening stock and maxima are in `content/backend/shops/resource_market.json`. All values are experimental (**Proposed**).
- **Frontier Forge (ECO03, ADR-0038).** Maíra refines at `frontier_forge`, in 1–20 repetitions per operation, instantly and with no failure chance:
  - 2 wood → 1 treated wood;
  - 3 capybara pelts → 1 treated leather;
  - 2 toxodon hides → 1 reinforced leather;
  - 3 animal bones → 1 bone plate;
  - 4 plant fiber → 1 fiber rope;
  - 2 bone plates + 1 fiber rope → 1 reinforced bone plate.

  All cost 0 TC. Metallurgy (opened by ECO07, ADR-0050, with the Highland Mine as the ore source): 3 iron ore → 1 ingot; 1 ingot → 2 metal fittings; 2 ingots → 1 metal plate. Refined `base_value` equals its inputs (8, 21, 30, 18, 12, 48; ore 6, ingot 18, fittings 9, plate 36).
  Davi buys and sells treated wood 5/12, treated leather 14/30, bone plate 12/26 and fiber rope 7/17 TC, with no opening stock and maxima of 40–60. All values are experimental (**Proposed**).
- **Individual weapons and the Weaponsmith Workshop (ECO04, ADR-0039).** Every weapon is one owned instance:
  - **Belt and wear.** At most two are carried, and the armed one is chosen by belt position. Each applied shot costs it 1 durability point. At 0 it can't fire, but it stays owned and repairable. **Proposed (ADR-0049):** the shot that breaks it puts it away and the explorer fights with the dinosaur alone until it is repaired; the claw slot holds no weapon on purpose. Weapons have ten times their former durability (bow and Besta 1,200, Bacamarte 1,400, others 1,500–1,600).
  - **Crafting.** Gael crafts one weapon per operation, into the belt or, when it is full, the bank vault:
    - Besta Tupi: 3 treated wood, 2 fiber rope, 2 bone plates, 0 TC.
    - Arco Longo de Ipê: 4 treated wood, 2 fiber rope, 3 terror bird feathers, 10 TC.
    - Firearms (available since ECO07, ADR-0050): Bacamarte 15, Pistola 15, Carabina 20, Mosquete 30 TC, with metal fittings or plates.
  - **Upgrades.** Up to +3. Each level adds 10% of base damage, rounded up (Besta 8 → 9 → 10 → 11; Mosquete 21 → 24 → 26 → 28), and costs the recipe's materials and coins times the level reached (Besta: 2 bone plates, 1 rope, 5 TC per level).
  - **Repairs.** A repair restores full durability for fixed materials plus 1 TC per 10 missing points. The starter bow repairs for free, with no materials.
  - **Binding.** Starter and converted weapons are bound; `BindOnEquip` models bind on their first worn shot.

  All values are experimental (**Proposed**). See `docs/economy/EQUIPMENT.md`.
- **Mount gear and the Mount Artisan (ECO05, ADR-0040).** Saddles and armor are owned instances installed on one dinosaur, one per slot (saddle, head, body, legs, accessory), at Casa da Montaria, on foot for the ridden one:
  - **Stats.** Natural stats (species, genes, level, Evolution) plus the installed, unbroken pieces' modifiers, once; then the hard limits. Gear changes speed by at most −30 %…+15 %. Equipping never heals.
  - **Pieces.** Trail raptor saddle +10 HP, +2 defense (180 durability). Reinforced saddle +25 HP, +6 defense, −2 % speed (240, `BindOnEquip`). Carnotaurus war saddle +20 HP, +3 damage, +4 defense, −1 % speed (220, `BindOnEquip`). Raptor bone barding +15 HP, +12 defense, −3 % speed (200). Ankylosaurus saddle +30 HP, +10 defense, −3 % speed (280), craftable since ECO07 (ADR-0050). Raptor head guard and leg wraps await fitted models.
  - **Crafting.** One piece per operation into the bag: trail saddle 2 treated leather, 2 fiber rope, 2 treated wood, 0 TC; reinforced saddle 2 reinforced leather, 2 bone plates, 2 fiber rope, 10 TC; carnotaurus saddle 3 reinforced leather, 2 treated wood, 1 reinforced bone plate, 15 TC; bone barding 2 reinforced leather, 2 reinforced bone plates, 1 fiber rope, 10 TC.
  - **Upgrades.** Up to +3; each level adds 10 % of each positive bonus, rounded up (barding +15/+12 → +17/+14 at +1), for the recipe's materials and coins times the level reached (barding: 1 reinforced bone plate, 1 fiber rope, 6 TC per level).
  - **Wear and repairs.** Each landed hit on a mounted dinosaur costs every ridden piece 1 point. A broken piece gives nothing until repaired; a broken saddle stays structural. A repair restores full durability for fixed materials plus 1 TC per 10 missing points times the recipe rate (trail saddle: 1 fiber rope, free).
  - **Starter.** Onboarding installs one bound trail saddle on the starter raptor; virtual saddles convert once into bound installed instances.

  All values are experimental (**Proposed**). See `docs/economy/EQUIPMENT.md#mount-gear-eco05`.
- **Regional production (ECO07, ADR-0050).** Six productive establishments are ECO02 merchants whose stock refills (or drains) with elapsed database time, computed only when a row is read: `stock = min(capacity, previous + elapsed × per_hour)`, never per tick.
  - **Serraria da Floresta** (Caetano, Outer Forest, 3,000 TC). Wood 2/6 (+90/h, capacity 400), treated wood 4/11 (+24/120), hardwood 7/22 (+6/30), plant resin 2/7 (+15/80), tree bark 1/3 (+45/200), charcoal 2/7 (+18/100). It buys fiber rope at 6 TC and works through 8 an hour.
  - **Pedreira do Basalto** (Bruna, River Basin, 3,000 TC). Raw stone 1/3 (+120/h, capacity 600), flint 3/8 (+40/200), basalt block 5/13 (+30/150), cut stone 4/11 (+20/100), limestone 2/6 (+30/160), mineral fragments 2/7 (+15/90). It buys wood (−30/h) and treated wood (−10/h).
  - **Mina de Ferro das Terras Altas** (Tobias, Ancient Highlands, 4,000 TC). Iron ore 3/8 (+60/300), copper ore 4/11 (+30/150), mineral fragments 2/7 (+25/120), rare minerals 18/52 (+2/12), crystal shard 25/72 (+1/6). It buys hardwood, charcoal and dinosaur hide.
  - **Curtume da Fronteira** (Inês, capital, 3,000 TC). Treated leather 9/26 (+8/60), reinforced leather 13/37 (+4/40), fine leather 15/44 (+2/16), leather strips 2/8 (+30/160), leather components 6/18 (+10/60). It buys pelts, dinosaur hide, bark and bones.
  - **Fazenda de Recursos** (Zélia, capital, 2,000 TC). Plant fiber 1/5 (+80/400), healing herb 5/15 (+12/80), seeds 1/3 (+30/160), animal feed 2/6 (+25/150).
  - **Oficina de Fibras** (Jaci, capital, 2,500 TC). Fiber rope 6/17 (+15/90), rustic cloth 6/18 (+10/60), fine cloth 13/40 (+3/18).
  - **Barter and orders.** Every counter barters and posts three or four supply orders per 24 h cycle, limited per cycle and per character. Example: Bruna takes 1 iron ingot for 15 TC, at most 15 lots a cycle and 5 per explorer. An order pays at most the base value of what it takes (**ECO07-A3**).
  - **Davi** also buys and sells hardwood 6/24, iron ore 2/9, cut stone 3/12, charcoal 2/8, rare minerals 15/60, crystal shard 20/80, fine leather 13/48 and fine cloth 11/44, with no opening stock.
  - **Metallurgy opens.**
    - Refining: 3 iron ore → 1 ingot; 1 ingot → 2 metal fittings; 2 ingots → 1 metal plate; 3 copper ore → 2 metal fittings.
    - Firearms: the Bacamarte and the Pistola add 2 flint and the Carabina 1 crystal shard. The Mosquete's upgrade adds 1 rare mineral per level.
    - New recipes: the hardwood Ipê Warbow (2 hardwood, 2 fiber rope, 3 terror bird feathers, 10 TC) and a fine raptor saddle (fine leather, fine cloth, leather components). The ankylosaurus saddle is available.
  - **New materials.** Twenty, with these base values (TC): hardwood 16, plant resin 5, tree bark 2, charcoal 5, raw stone 2, cut stone 8, flint 6, basalt block 10, limestone 4, mineral fragments 5, copper ore 8, rare minerals 40, crystal shard 55, fine leather 34, leather strips 6, leather components 14, rustic cloth 14, fine cloth 30, seeds 2, animal feed 4.

  All values are experimental (**Proposed**). See `docs/economy/NPC-COMMERCE.md#regional-production-eco07`.

- **Crafting stations (`BE011-I01`).** Crafting stations are defined in the backend content catalog by region, coordinates and interaction radius, and the server derives which stations are in range from the character's authoritative position (clients never supply a station id). `capital_workbench` sits in `capital` at `(1200, 800)` cm with a **600 cm** (6 m) interaction radius. Recipes with no station id may be crafted anywhere.
- **Kill reward proximity (`BE006`).** A character is eligible for a creature kill reward only when in the creature's authoritative region and within **2,000 cm** (20 m) of the defeat position.
- **Item binding (`BE001`, `BE002`, `BE008`).** Unique items declare a `bind_policy` in `items.json`: `None` (default, freely tradable), `BindOnPickup` (sets `ItemInstance::bound = true` on mint/grant; e.g., `reinforced_saddle`), or `BindOnEquip` (sets `ItemInstance::bound = true` permanently the first time the item is equipped; e.g., `frontier_weapon`, `frontier_armor`). Stackable items never bind. Bound items are refused in direct trades, marketplace listings and mail attachments.
- **Idempotency retention window (`BE012-I04`).** Operation receipts are retained for **24 hours** (`86,400,000 ms`). Compacting receipts older than 24 h advances a per-actor `OperationId` high watermark; any retry or older `OperationId` at or below the actor's watermark (or any UUIDv7 / retained receipt older than 24 h) is refused as expired instead of re-executing.
- **Territory contest scoring (`BE017`, `BE25`).** Capture points are strictly server-computed: each validated `TerritoryContest` action by an eligible guild member standing inside the territory's region during an open contest window awards **10** control points with a **5,000 ms** per-character cooldown.

## New mounts, fauna and frontier ranged weapons in backend catalog (Proposed, ADR-0028 + 2026-12-01 asset pack)

- **Besta Tupi (ADR-0028 alignment).** Backend catalog aligns `besta_tupi` with ADR-0028: attack bonus **8**, range **1,200 cm**, cooldown **28 ticks**, reload **18 ticks**, durability **120**, bound to the real `besta_tupi` visual asset (`placeholder_visual: false`).
- **Primitive frontier firearms.** `bacamarte_silex` (level 3, `BindOnEquip`, attack **18**, HP **+15**, range **650 cm**, cooldown **36 ticks**, reload **24 ticks**, durability **140**, close-range Carnotaurus synergy) and `carabina_explorador` (level 4, `BindOnEquip`, attack **15**, defense **+2**, speed **+150 bps**, range **1,600 cm**, cooldown **32 ticks**, reload **20 ticks**, durability **160**, long-range Raptor kiting). Both are craftable at `capital_workbench` and stocked by `frontier_trader`.
- **Terror Bird fauna (`outer-forest`).** `terror_bird` (155 HP, attack 22, defense 6, 58 XP, 11 tokens, respawn 35 s) and mini-boss `terror_bird_alpha` (420 HP, attack 36, defense 14, 185 XP, 38 tokens, respawn 240 s) drop stackable crafting materials `terror_bird_feather` and `terror_bird_talon` (with `terror_bird_alpha_boss` also able to drop `carabina_explorador`).
- **Carnotaurus & Ankylosaurus mount families and saddles.** Six mount palettes added to `progression/levels.json` while preserving `raptor_forest` as starter mount: `carnotaurus_forest` (lv 4), `ankylosaurus_moss` (lv 5), `carnotaurus_crimson` (lv 6), `ankylosaurus_iron` (lv 7), `carnotaurus_obsidian` (lv 8), and `ankylosaurus_ember` (lv 9), paired with craftable/purchasable `BindOnEquip` mount gear `carnotaurus_saddle` (lv 4, +8 atk / +10 def / +40 HP / +500 speed bps) and `ankylosaurus_saddle` (lv 5, +4 atk / +20 def / +85 HP / +250 speed bps).

## Proposed — Terror Bird Roost (content revision 8)

The Outer Forest roost is an exclusive territorial hunting ground northeast
of the meadow, centered at (6050, −4575) cm. Its half extent is 740 cm.
Four birds patrol within the habitat. The first flock fills on arrival.
Vacant slots respawn after 700 ticks, spaced at least 45 ticks apart.
After three regular arrivals the next bird is an alpha if no alpha lives. The existing predator lives at
`creature-home`, separately from the herds. The Outpost farm, mixed
capybara meadow and exclusive toxodon wallow retain their resident lists.

| Proposed form | Public ordinal | Walk / run cm per tick | HP | XP | Attack damage / reach / cooldown | Footprint / body half length / width (cm) |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| Terror Bird | 17 | 8 / 19 | 155 | 58 | 22 HP / 45 cm / 32 ticks | 50 / 66 / 29 |
| Alpha Terror Bird | 18 | 8 / 21 | 420 | 185 | 36 HP / 55 cm / 36 ticks | 65 / 77 / 37 |

Both detect intruders within 650 cm, sound the alarm within 750 cm,
pursue for 70 ticks, pause for 30 ticks and wander for 50 ticks. Corpses
persist for 80 ticks. The initial spread is 450 cm. Birds, portraits and
positional audio share the public keys `terror-bird` and `terror-bird-alpha`.

### ORIGIN-RIDER-ARC — Proposed mounted aim and rider view, wire 1.8

A seated explorer can fire about 110 degrees to either side of the mount's current server heading. The inclusive sector allows 364 units of rearward displacement per 1,000 units of lateral displacement. All mount families and all three ranged weapons share this catalog value. The server checks the actor and target on the resolution tick. Outside the sector the ranged component spends no cooldown and inflicts no damage. An already legal mount melee strike can resolve independently. On foot the explorer can turn the whole body and fire at any bearing.

Wire 1.8 carries an optional selected target lifetime, verified against the authenticated connection's region and view. Recipient-local row indices, the reserved dismount landing and remaining transition ticks synchronize rider presentation. The public row reserves bounded appearance and PvP-state fields. [Rider aim and saddle transitions](decisions/ORIGINS-RIDER-ARC.md)

## Proposed — Frontier player combat

A region declares its protected rectangles in centimeters. The initial Explorer Outpost
protects x −3500 through 2250 and z −2250 through 3500, including the edges. The Outer
Forest has no protected ground. Shift-click a player to engage. A regular click follows.
Movement keys steer an engaged explorer manually while the weapon continues to cycle.
Escape disengages. Hunting and cooperative creature damage remain available inside the base.

A connected, living player can attack another connected, living player in the same region
only from outside a safe zone. The server checks both positions, the current lifetimes,
line of sight, reach, mounted aim arc and the independent weapon and mount cooldowns
when resolving the tick. A successful attacker remains vulnerable for 60 ticks (3 s),
including after stepping inside the perimeter. A player inside may never initiate an
outgoing hit. An unmarked player inside is always protected. Reconnecting cannot fire
from inside, duplicate a shot, shorten a cooldown or cancel a live combat tag.
Passages honor the combat lock. A same-tick exchange can defeat both participants.

A PvP death returns the player to a protected regional arrival pad after the usual death
delay. A respawned explorer has 80 ticks (4 s) of bilateral PvP immunity. Creature combat,
experience and the current wallet rules apply as before. PvP awards no items, XP or cash.

## Proposed — Frontier farmstead identities and private barter

The Outpost supports three working farmers and direct barter with explorers. Catalog revision 9 appends grower, storekeeper and carter at public ordinals 19 through 21. Existing creature, rider and mount ordinals retain their values. Wire 1.10 reserves public action 9 for farm work. The authenticated farm intention and private farm notice carry the trade revision. The server confirms inventory changes after the database commits the exchange. Nearby explorers receive the visible work animation. Their snapshots omit the trader's private inventory.

### Proposed farmer work and barter values

Iara tends the growing beds, Bento sorts supplies and Rosa hauls timber in the Outpost. They follow their two authored stations at 5 cm per tick and work for 145, 190 and 115 ticks respectively. Each character can help Iara gather two plant fibers every 20 seconds. Her stockroom supplies the fibers. Iara offers two plant fibers for one wood, Bento offers one healing herb for two plant fibers, and Rosa offers one wood for two plant fibers. These are the existing `plant_fiber`, `wood` and `healing_herb` stackable materials.

Merchant interaction requires a live, controlled character within 350 cm and a clear line to the worker. At opening, each worker holds 48 output units and 12 input units. The worker produces one output unit per two minutes of elapsed time up to 48 stored units. Player and merchant material stacks cap at 999. A private quote shows the player's material bag and the merchant's available output. The accepted revision atomically updates both inventories and records opposing quantities for the same materials. A matching replay returns the committed receipt. A stale conflicting proposal returns a fresh quote.

The three working residents occupy normal visible entity rows within range and use no character seats. All 64 controlled characters can still share the same Outpost view with the farmers.

## Frontier arsenal · Proposed

Catalog revision 10 appends three Hunter’s Bag slots. Shared public weapon IDs are stable. The server uses the same range, damage, firing interval and reload period for mounted and on-foot shots in PvE and PvP. One accepted shot produces one damage event, including the pistol’s paired visual flash.

| Slot | Weapon | Role | Range | Damage | Firing interval | Reload |
|---|---|---|---:|---:|---:|---:|
| 3 | Twin-Barrel Flintlock | Short pursuit | 1,050 cm | 7 HP | 18 ticks | 12 ticks |
| 4 | Ipê Warbow | Quiet sustained hunting | 1,400 cm | 10 HP | 22 ticks | 14 ticks |
| 5 | Alpha Hunter Musket | Long-range burst | 1,950 cm | 21 HP | 44 ticks | 30 ticks |

The quartermaster stocks 4 pistols at 175 tokens, 6 bows at 190 and 2 muskets at 350. The capital workbench recipes use 3 timber, 3 capybara pelts and 2 bones for the pistol, 5 timber, 4 plant fiber and 2 terror-bird feathers for the bow, and 6 timber, 5 bones, 2 pelts and 2 talons for the musket. Recipe costs are 30, 30 and 50 tokens at levels 3, 3 and 5. Toxodons supply the existing animal-bone material. Alpha terror birds and ancestral toxodons can also drop a bow or musket respectively. The older blunderbuss and carbine economy entries now follow the shipped simulation values for damage, range and timing.

The backend entry for the juvenile in the outpost pen mirrors its existing 12 HP, 8 experience, 12-second return and one pelt. Its modeled kill grants no tokens (**Proposed**). This lets all ranged crafting materials resolve across region and economy catalogs.

## Frontier sectors · Proposed

Catalog revision 11 appends River Basin (online region 3) and Ancient Highlands (4) to Explorer Outpost (1) and Outer Forest (2). The four sectors form a chain with six directional passages. Every return passage lands on a separate clear arrival pad. The Outpost retains its sanctuary. All three wilderness sectors follow the existing consensual Frontier PvP rules outside safe zones. The basin’s sandbar and the highlands’ fossil watchpoint are guild territory markers.

| Resident | Temperament | Walk / pursuit (cm per tick) | HP | Strike damage / reach / interval | XP |
|---|---|---:|---:|---|---:|
| Irritator | Territorial | 8 / 23 | 190 | 24 HP / 66 cm / 29 ticks | 80 |
| Alpha Irritator | Territorial | 9 / 25 | 480 | 39 HP / 78 cm / 34 ticks | 218 |
| Megatherium | Defensive | 4 / 10 | 390 | 29 HP / 70 cm / 44 ticks | 110 |
| Alpha Megatherium | Territorial | 4 / 12 | 850 | 46 HP / 84 cm / 52 ticks | 306 |

The oxbow supports four Irritators. The ancestral glade supports three Megatheria. Each territory spans 900 cm in each direction from its center. After two regular spawns, the next eligible spawn is an Alpha. At most one Alpha lives in a territory at a time. Vacated slots return after 760 ticks in the oxbow and 1,000 in the glade. The Alpha Megatherium’s heavy rush signals for 25 ticks, advances for up to 13 ticks at 21 cm per tick and inflicts 52 HP per contacted character once, with a 120-tick cooldown. The current simulation represents the defensive animal’s durability through HP and its reaction to being attacked. The backend catalog also records separate defense ratings for its economy service.

Each new family has a guaranteed Alpha trophy, a local hunting quest and a capital workbench recipe. The exact backend roll weights, crafting costs, quest rewards and guild capture thresholds are authored in the revision 3 backend catalog.

## Origins open-world hunting pilot (Proposed)

A passive animal flees its attacker. A defensive animal may retaliate against the attacker; territorial predators can detect nearby living players and enlist nearby members of their own group. An animal that loses its target or reaches the limits of its pursuit returns home. Regional species definitions control flight, chase, rest and recovery. Existing encounter rewards, player XP and mounted combat rules still apply.

Every eligible wildlife defeat rolls the species' configured ground-drop chance before its existing loot table. Proposed chances are 10/25/50% for juvenile/common/elder capybaras, 35/70% for common/ancestral toxodons and 45/80% for common/alpha terror birds. Irritators and megatheria use 35/70% for regular/alpha. The forest encounter uses 25%. Operators can edit the chances, rarity indicators, pickup distance, lifetime and active population cap in [the ground-loot configuration](../content/ground-loot.json). The existing [backend loot tables](../content/backend/loot_tables/loot_tables.json) supply the items, weights and quantity ranges.

Any living player within 150 cm of the drop is eligible, including a player who did not strike the animal. The closest player with room for the full quantity receives it. Equal distances resolve by ascending character ID. Ground items expire 30 seconds after the authoritative defeat, including time spent offline. Up to 128 live drops per region and 32 per nearby viewer are proposed for this pilot. Claimed items occupy canonical economy slots and follow the item's ordinary stacking or instance rules. The default bag holds 30 slots. Merchant goods and hunting loot share those slots.

## Proposed — Colossal wildlife and Awakening of the Titans

Catalog revision 13 places one defensive Ancestral Brontosaurus in the Titan Clearing of Outer Forest (60 m east, 5 m north) and one territorial Tyrannosaurus Rex in the Fossil Escarpment of Ancient Highlands (34 m east, 10 m north). The atlas marks both habitats. Each wild resident returns to its home after disengagement and respawns 80 seconds after its corpse clears. Their public ordinals are 26 and 27. The initial residents wear Ancient Forest and Primeval Forest. Successive spawn generations cycle the other two authored palettes of each species. All four LODs keep the same palette for a lifetime.

| Wild resident | HP / XP | Walk / pursuit (cm per tick) | Planted primary attack | Rear tail sweep | Cooldown from contact |
|---|---:|---:|---|---|---:|
| Ancestral Brontosaurus | 1,800 / 400 | 7 / 13 | Thunder Stomp hits all live explorers within 6.45 m after 17 ticks | Rear half-circle, 7.20 m after 11 ticks | 80 ticks, 26 HP |
| Tyrannosaurus Rex | 1,250 / 340 | 12 / 27 | Crushing Bite hits the pursued explorer in the forward half-circle within 4.60 m after 12 ticks | Rear half-circle, 4.90 m after 9 ticks | 56 ticks, 34 HP |

Wild attacks use the actor's planted heading and live positions at contact. Player clearance and melee reach use a rounded trunk aligned to the animal's heading. The neck and tail span beyond the trunk. The Rex can also roar, then charge along its announced lane for up to 18 ticks at 42 cm per tick. Its roar applies no status effect. Each wild resident uses the existing Ground Loot roll at 75 percent.

The cooperative event key is `awakening_of_the_titans`. Its EXP World Boss definitions are `ancestral_brontosaurus` and `tyrannosaurus_rex` in `content/backend/world_bosses/`. Each references its shipped creature ordinal through the existing EXP catalog-key field. The proposed profiles use 500,000 and 400,000 encounter HP respectively and the existing participation rules, vulnerable phase and effective-damage settlement. With five qualifying contributors, a player who dealt 30 percent of eligible damage earns approximately 3,000 of the configured 10,000 Tupi Coins. The EXP encounter operator owns the shared ledger and the placement of 20–40 physical drops. The wild residents have their own ordinary HP and loot and award zero Tupi Coins. Cooperative event activation depends on integration of the EXP World Boss runtime.

## Explorer City · Proposed

The capital now spans 88.5 × 145.5 m (the northern 42 m since the Grand Frontier Ranch district, ADR-0051) and has sixteen outdoor establishments in eight districts. Players arrive on the existing six plaza pads. Main streets reach every counter with 1.5 m of navigation clearance on either side. The bank, stable and three farm workers retain their current services. Future crafting, commerce, clan, expedition and event options identify their availability before accepting input. The outer forest portal and the former sanctuary boundaries remain in service. New counters stand in protected ground. [City layout](city/CITY-LAYOUT.md) · [Service contracts](city/BUILDING-CATALOG.md)

## Proposed — Grand Frontier Ranch (ADR-0051)

[ADR-0051](decisions/ADR-0051-grand-frontier-ranch.md). A walled mount district north of Explorer City, through a monumental gate on the forge street. Tainá's counter (`grand_ranch`) shows *Exemplares*, *Comércio de montarias* and *Criação*; ADR-0052 opens the first two.

- **Pens.** Open exhibits: raptor (3 slots), carnotaurus (2) and ankylosaurus (2). Prepared: parasaurolophus (2) and triceratops (2). A raptor training ring and recovery yard (1 each) and an empty breeding reserve complete the set. Slots carry no individual, genes or price.
- **RANCH-A1.** Only a family with mount support (the starter raptor, or a Casa da Montaria stable mount of that family) may open a pen; others stay prepared.
- **RANCH-A2.** Predator and herbivore pens keep 8 m between fences.
- **RANCH-A3.** Slot inset 1.2 m and roam inset 0.8 m from the fence. Slot spacing: raptor 3 m, carnotaurus and ankylosaurus 4 m, parasaurolophus and triceratops 5 m. Minimum pen side: 10, 11 and 12 m for the same groups.
- **RANCH-A4.** Each slot has an inspection point outside its pen, protected and walkable, within 8 m with a clear line of sight, and a plaque within 3 m of it on the fence.
- **Presentation.** All client-side; nobody can attack, push, capture or loot an exhibit.
  - Animals drawn at once: 3/5/7/9 by graphics profile, within 60 m.
  - Workers drawn at once: 2/3/5/5, within 55 m.
  - Viewing volume radius: 2.2 m.

All values are experimental (**Proposed**).

## Proposed — Dinosaur commerce (ADR-0052)

[ADR-0052](decisions/ADR-0052-dinosaur-commerce.md). Tainá sells real individuals at the Grand Frontier Ranch (*Exemplares* and *Comércio de montarias* are open; *Criação* stays coming soon). A dinosaur is never a stack. It keeps its MountInstanceId (the registry number), its genes, its experience and its health when it changes hands, and arrives unselected at the Casa da Montaria.

- **Ownership.** An explorer may own up to 16 dinosaurs, several of one family. Experience, selection and checkpoints belong to the individual. The starter raptor and every existing animal keep what they earned.
- **Stock.** Capacity, initial stock and restock interval per family:
  - raptor: 6, 4, one every 45 min;
  - carnotaurus: 4, 2, one every 90 min;
  - ankylosaurus: 4, 2, one every 120 min.

  Levels are drawn from 1–3 (weights 60/25/15 for raptors, 50/30/20 for the others). Genes are rolled once, at stock entry. Stock persists across restarts and nothing a player does rolls a new animal.
- **Price.** `ceil(base × min(4×, rarity + 10 % per level above 1))`.
  - Base: raptor 300, carnotaurus 550, ankylosaurus 650 TC. Parasaurolophus and triceratops are priced at 300 TC but have no stock until they gain mount support.
  - Rarity: Common 1×, Uncommon 1.4×, Rare 2×, Legendary 3×, Mythic 4×.
- **Payment.** Coins, materials, or half of each.
  - One bundle unit (4 wood, 4 capybara pelts, 2 animal bones) is worth 30 TC, at the best price any merchant pays for those goods.
  - Materials: `ceil(price / 30)` units. Mixed: half those units rounded down, plus the coin remainder.
  - Coins go to the ranch treasury. Materials are consumed as feed and bedding. Saddles are never included.
- **Buyback.** Prepared, disabled. It will refuse mounted, incapacitated, reserved and breeding animals.

All values are experimental (**Proposed**).

## Proposed — Independent life and frontier justice (ECO06)

[ADR-0041](decisions/ADR-0041-life-and-justice.md). Every value below is **Proposed** and changes only with playtest or `tbg-balance` evidence.

| Rule | Value |
|------|-------|
| Explorer maximum health | 120 |
| Fallen dinosaur shown on the ground | 3 s |
| Gear wear on a dinosaur's fall | 10 % of full durability, each installed piece |
| Weapon wear on the explorer's death | 5 % (wild), 10 % (PvP) of full durability |
| Stable recovery delay after a fall | 120 s |
| Free basic recovery | 25 % of the dinosaur's maximum |
| Healing herb / Tônico Restaurador | 45 / 80 HP, explorer |
| Mount balm / mount restorative tonic | 100 / 250 HP, standing dinosaur |
| Healing cooldown | 30 s per group (explorer, mount), out of combat only |
| Self-defense window after being struck | 30 s |
| Initiator combat tag | 30 s |
| Outsider time | 600 s |
| Bandit time | 1800 s, +900 s per further unlawful kill, cap 7200 s |
| Notoriety by unlawful kills in the streak | 1 Procurado, 2–3 Perigoso, 4–6 Criminoso habitual, 7+ Fora da lei |
| PvP loot | min(10, ⌊10 % of eligible material units⌋) |
| Loot exclusive to the winner | 30 s, then back to the victim |
| Victim loot protection | 10 min |

## Proposed — Explorer equipment (ADR-0056)

[ADR-0056](decisions/ADR-0056-human-equipment.md). Fourteen slots (head, chest, shoulders, arms, hands, legs, feet, waist, back, backpack, amulet, two rings, utility) hold individual wearables crafted, upgraded and repaired at the Ateliê do Explorador (Jaci) and the Armaria Ancestral (Ubiratã). Gear acts on foot only; mounted, every blow still lands on the dinosaur. Every value below is **Proposed** and changes only with playtest or `tbg-balance` evidence.

| Rule | Value |
|------|-------|
| Worn totals (clamped) | defense 0–60, maximum life +0–60, mobility −1,500…+500 bps |
| Upgrade | +10 % of every positive bonus per level, rounded up; up to level 3 at both counters |
| Walking step | `round(11 × (10,000 + bps) / 10,000)` cm per tick, 2–100; light and medium outfits keep 11, a full heavy set 10 |
| Wear on foot | 1 point per worn piece for every hit that costs the explorer health |
| Wear on the explorer's defeat | 5 % (wild), 10 % (PvP) of full durability, each worn piece |
| Broken piece | stays worn and visible, gives nothing; never destroyed |
| Repair | the family's materials plus 1 TC per 10 missing points times the family rate |
| Bag | backpacks, belts, pouches and bedrolls add 1–6 slots while worn; at most 72 slots |
| Wearing, removing, dyeing | alive, on foot, not climbing, not in combat; anywhere, free |
| Dyes | 16 shared colours (natural first), cosmetic only |
| Attire notices | at most **eight per session per tick**, once per entity and attire revision |
| Metal pieces (War set, bronze details) | awaiting a mining source |

## Proposed — Prehistoric Wildlife (content revision 16)

[ADR-0042](decisions/ADR-0042-prehistoric-wildlife.md). Ten species and one elite form join the frontier at public ordinals 28–38. Every value below is **Proposed** and changes only with playtest or `tbg-balance` evidence. Movement is in cm per tick at 20 ticks per second. Wild residents award experience only.

| Species (habitat) | Temperament | Levels | HP / XP | Walk / run | Attack: damage / reach / cooldown | Charge: damage, lane |
|---|---|---:|---:|---:|---|---|
| Gasparinisaura (Fern Grove) | Passive, flees with its group | 1–4 | 30 / 20 | 7 / 18 | — | — |
| Jakapil (Fern Grove) | Defensive, short counter | 3–6 | 75 / 40 | 5 / 12 | 8 / 35 cm / 28 ticks | — |
| Buitreraptor (Dense Forest Corridor) | Territorial pair | 4–8 | 85 / 45 | 8 / 20 | 12 / 40 cm / 22 ticks | — |
| Mussaurus (Conifer Vale) | Defensive group | 5–9 | 125 / 55 | 5 / 12 | 12 / 55 cm / 34 ticks | — |
| Bauruemys (Primordial Marsh) | Passive, slow, armored | 4–7 | 90 / 40 | 3 / 6 | — | — |
| Campinasuchus (Dry Banks) | Territorial | 7–11 | 160 / 70 | 5 / 16 | 20 / 45 cm / 30 ticks | 24, 2.0–4.5 m |
| Austroraptor (Riparian Woods) | Territorial | 11–15 | 245 / 95 | 9 / 23 | 27 / 55 cm / 28 ticks | 32, 3.0–6.5 m |
| Stegouros (Fossil Slopes) | Defensive, telegraphed rear tail blow | 10–14 | 230 / 90 | 4 / 10 | 18 / bite 1.75 m, tail sweep 2.90 m after 16 ticks / 44 ticks | — |
| Secernosaurus (Highland Vale) | Defensive herd | 12–16 | 280 / 100 | 6 / 15 | 18 / 55 cm / 36 ticks | — |
| Aucasaurus (Predator Clearing) | Territorial | 16–20 | 500 / 155 | 10 / 25 | 35 / bite 3.05 m, rear sweep 3.30 m / 40 ticks | 42, 4.0–8.0 m |
| Alpha Aucasaurus, every third spawn | Territorial elite | 20–23 | 820 / 260 | 10 / 26 | 46 / bite 3.40 m, rear sweep 3.70 m / 44 ticks | 54, 4.2–8.5 m |

| Material | Base value | Market buy / sell, stock cap | Crafting use |
|---|---:|---|---|
| Dinosaur hide | 14 | 8 / 20, 100 | 3 → 1 reinforced leather |
| Osteoderm fragment | 12 | 7 / 17, 100 | 3 + 1 fiber rope → 1 reinforced bone plate |
| Theropod feather | 15 | 9 / 22, 80 | Ipê Warbow alternative fletching (4 per bow) |
| Shell fragment | 11 | 6 / 15, 100 | 4 + 1 fiber rope → 1 reinforced bone plate |
| Predator tooth | 22 | 13 / 32, 40 | 2 + 1 fiber rope → 1 reinforced bone plate |

Ground-loot chance is 25 % (Gasparinisaura), 30 % (Jakapil, Bauruemys), 35 % (Buitreraptor, Mussaurus), 40 % (Campinasuchus, Stegouros), 45 % (Austroraptor, Secernosaurus), 50 % (Aucasaurus) and 80 % (Alpha).
