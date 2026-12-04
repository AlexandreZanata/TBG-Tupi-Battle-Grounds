# Consumables (ECO06)

Decision: [ADR-0041](../decisions/ADR-0041-life-and-justice.md) §5. Values **Proposed**.

| Item | Name (pt-BR) | Heals | Target | Group | Source |
|------|--------------|-------|--------|-------|--------|
| `healing_herb` | Erva medicinal | 45 | Explorer | `HumanHealing` | Farm, Botica |
| `stamina_tonic` | Tônico Restaurador | 80 | Explorer | `HumanHealing` | Botica (buy, prepare) |
| `mount_healing_balm` | Bálsamo de montaria | 100 | Standing dinosaur | `MountHealing` | Botica (buy, prepare) |
| `mount_restorative_tonic` | Tônico restaurador de montaria | 250 | Standing dinosaur | `MountHealing` | Botica (buy, prepare) |

The item id `stamina_tonic` is kept for existing bags and recipes; only its name changed.

## Rules

- **Where and when.** Anywhere, out of combat: no recent player fight (the PvP tag) and no creature's blow (the combat lock).
- **Cooldown.** 30 s per group, stored as a deadline, so relogging does not reset it. Explorer and mount groups are independent.
- **Target.**
  - An explorer item heals the explorer, mounted or on foot.
  - A mount item heals one owned, standing dinosaur: ridden, parked or stabled.
  - A fallen dinosaur needs the stable's recovery first.
- **Never above the maximum.** An item is refused when the body is already whole.
- **One transaction.** In one authority transaction the server:
  1. stores the live state;
  2. finds the item at the named position of the field inventory (slot order) and checks it, the target, combat and the cooldown;
  3. takes one unit;
  4. sets the cooldown;
  5. advances the life revision;
  6. writes a receipt (`life_receipts`: item, target, health before and after).

  The region then applies the heal. A replay of the same revision applies nothing again; another request at a stored revision is a conflict.

## Using them

- *Recuperação* tab at the Botica or at Casa da Montaria: both bodies' health and cooldowns, and the bag's healing items with *Usar em mim* / *Usar em* the dinosaur.
- Wire: `IntentKind::Life { revision, action: LifeAction::Consume { slot, mount } }` (`mount` 0 for the explorer).

## Not in scope

Hunger, thirst, stamina, poisons and timed effects.
