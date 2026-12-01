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
