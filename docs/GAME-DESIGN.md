# TBG Origins — Game Design Proposed Additions (ADR-0030)

This file tracks **Proposed** gameplay rules and tuning parameters introduced alongside Origins architectural decisions until promoted into full canon.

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

## Proposed — Authoritative Space Blocking & Multi-Ring Dismount (MOTION08–MOTION10)

- **Body separation margin (`BODY_MARGIN_CM`)**: `4 cm` minimum horizontal clearance between blocking body colliders (`MountedPlayer`, `OnFootPlayer`, `ParkedMount`, `FarmCreature`, `HostileCreature`). `DecorativeEntity` never blocks.
- **Sweep-and-Slide**: Deterministic integer displacement tries full step -> tangential circular slide (`82%` speed) -> axis-aligned slide, guaranteeing zero penetration, zero tunneling, and zero jitter.
- **Anti-blocking safeguards**: Passage triggers, arrival spawn pads, Casa da Montaria yard, and disconnected characters in disconnect grace never deadlock live player movement.
- **Multi-ring dismount landing**: Evaluates 8 deterministic directions across two rings (`dismount_offset_cm` and `dismount_offset_cm + 55 cm`), requiring both static walkability and `point_clear_of_bodies` so a dismounting rider never lands inside another player, mount, creature, or obstacle.

## Proposed — Dual Mounted Combat & Auto-Farm (ADR-0030)

- **Simultaneous Mounted Dual Attack (`EntityAction::DualAttack = 8`)**: When mounted and issuing an attack (`AttackKind::Ranged`) against a target inside melee bite reach (`attack.range_cm`) while both mount melee (`Vitals::next_melee`) and equipped ranged weapon (`Vitals::next_attack`) cooldowns are ready, the authoritative server executes both hits simultaneously (`melee.damage_hp + weapon.damage_hp`) and broadcasts `EntityAction::DualAttack` (`action_seq` incremented once). Independent cooldowns (`next_melee` vs `next_attack`) allow the mount to bite (`EntityAction::Strike`) inside melee reach while the ranged weapon is reloading, and fire `EntityAction::Shoot` outside melee reach or while dismounted. Explicit `AttackKind::Melee` (`KeyE`) remains melee-only.
- **Auto-Farm Species Panel (`game/autofarm/`)**: Scans nearby living wild/farm species within **28 m**, sorts unique species by nearest distance (up to 4 cards), and displays species 3D portraits directly above the bottom-left Hunter's Bag button (`left: 16 px, bottom: 102 px` when Bag closed; `left: 448 px, bottom: 102 px` when Bag open). Selecting a species locks `Orders` into continuous autonomous hunt inside the active `28 m` anchor radius (`melee_brawl = true` to close into simultaneous `DualAttack` melee + firearm range). Manual movement/combat keys (`WASD`, arrows, right-click move, `Esc`) or clicking `[X]` cancels Auto-Farm cleanly.

## Proposed — Game Audio Mix, Spatial Cutoff & Bilingual i18n (`pt-BR` / `en-US`)

- **Default mixer buses (`SettingsState`)**: `master_volume = 0.85` (85%), `ambient_volume = 0.65` (65%), `sfx_volume = 0.90` (90%), `voice_volume = 0.95` (95%), `muted = false`, `periodic_barks = true`.
- **Ambient loop & ducking**: Region-driven prehistoric stereo ambient loops (`capital`: `outpost_prehistoric.ogg` ~-21.0 LUFS; `outer-forest`: `forest_creepy.ogg` ~-20.5 LUFS) with a **2.0 s** smooth region crossfade and ambient voice ducking toward **55%** gain whenever character speech plays.
- **Spatial audio & wildlife**: **28 m** maximum hearing cutoff with quadratic distance rolloff and bounded stereo pan `[-0.85, 0.85]`; living nearby creatures (`<= 24 m`) emit sparse wildlife `call` cues every `10–22 s` alongside rising-edge attack, dual-attack, weapon shot, reload, and defeat SFX.
- **Bilingual i18n & periodic character barks**: Full UI localization (`pt-BR` and `en-US`) defaulting to `Auto` OS/browser locale detection (`TBG_LANG`, POSIX `LC_*`/`LANG`, Windows `GetUserDefaultLocaleName`, Web `navigator.language`) with live switching via the `[O]` / `KeyO` Settings modal; `explorer_default` voices play `idle` lines every `35–65 s` (when `periodic_barks` is enabled), event barks on cooldown (`combat >= 14 s`, `victory >= 10 s`, `mount >= 8 s`, `hurt >= 10 s`), and an immediate `greeting` on explicit locale change.
