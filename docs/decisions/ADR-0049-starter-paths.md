# ADR-0049: Three Paths of the Frontier — starter species, starter weapons and the claw slot

- **Status:** Proposed. Requested by the owner on 2026-12-05 ("TBG Origins — Three Paths of the
  Frontier, Etapa 2/2", with the weapon and Auto-Farm notes of the same day). Nothing is deployed.
- **Date:** 2026-12-05
- **Extends:** ADR-0024 (Evolution), ADR-0030 (arsenal, Casa da Montaria), ADR-0035 (onboarding,
  individuals), ADR-0039 (individual weapons), ADR-0040 (mount gear), ADR-0044 (body contact).
  Wire 1.20 → 1.22 (1.21 is taken by an unmerged branch), content catalog revision 18, backend
  migration 1013.

## Context

A new explorer could only start on the Raptor with the Explorer's Bow. The owner asked for three
starter species and three starter weapons, nine fair combinations with no classes or hidden bonuses,
and for the Parasaurolophus and the Triceratops to grow through their own Young, Adult and Alpha forms.
Only the starter line could evolve; every Casa da Montaria species shared the Raptor's natural attack
and defense, and onboarding installed the one saddle listed among the starter items on any species.
Separately, a broken weapon stayed in the hand, so a player on Auto-Farm stood still "trying to shoot".

## Decision

1. **Species lines.** A Casa da Montaria entry may carry its own `evolution` forms, `natural_damage_hp`
   and `defense`. Absent fields keep today's values, so Carnotaurus and Ankylosaurus are unchanged. A
   line's forms follow the experience of that line only, exactly like the Raptor: the character's
   `mount_key` stays the line key and the ridden form is the last one its experience reached.
   `MountGrowth` keeps one canonical genetic formula; only its base (HP, step, damage, defense per
   form) now comes from the coat. Gene odds are unchanged.
2. **Content (revision 18).** `parasaurolophus` and `triceratops` join `stable_mounts`; they and their
   forms append at public ordinals 39–44 so no earlier ordinal moves. Each has its own rig
   (`parasaurolophus_crested_v1`, `triceratops_frill_v1`), saddle item and body profiles. The
   Triceratops is heavy but pushes no harder than the Ankylosaurus.

   | Species | HP (Young / Adult / Alpha) | Natural damage | Defense | Speed |
   |---|---|---:|---:|---|
   | Raptor | 100 / 130 / 160 | 10 | 4 | 15 cm/tick (3.0 m/s) |
   | Parasaurolophus | 108 / 140 / 173 | 10 | 5 | 14 cm/tick (2.8 m/s) |
   | Triceratops | 115 / 150 / 184 | 9 | 6 | 13 cm/tick (2.6 m/s) |

   Forms are reached at 100 and 300 experience; Adult and Alpha HP follow the Raptor's +30 % / +60 %.
3. **Onboarding.** Each starter species names the saddle it is born wearing; the server installs that
   one (older catalogues keep the shared starter item). The offer is three species and three weapons,
   version 2. The transaction, the single genetic roll, no rerolls and existing characters are
   unchanged.
4. **Starter weapons.** Equal sustained damage (6.67 HP/s), bound on pickup, free basic repair:

   | Weapon | Damage | Range | Cooldown | Reload |
   |---|---:|---:|---:|---:|
   | Arco de Explorador (unchanged) | 8 | 1,150 cm | 24 ticks | 16 ticks |
   | Besta de Aprendiz | 10 | 1,100 cm | 30 ticks | 20 ticks |
   | Bacamarte de Aprendiz | 12 (one event per shot) | 750 cm | 36 ticks | 26 ticks |

   The brief proposed 12 m for the crossbow. At 12 m and 10 damage it would beat the craftable Besta
   Tupi (8 damage, 12 m, 1.4 s) on every axis, so the apprentice gives up 1 m: the Besta Tupi keeps
   the longer reach, the faster reload and free trade. The Bacamarte de Sílex (15 damage, 7.8 m,
   level 3, +15 HP) stays strictly stronger than its apprentice. The apprentice weapons have no upgrade
   recipe: the armoury view is bounded at 24 recipes by the wire, and an upgraded Besta Tupi or
   Bacamarte de Sílex should outgrow a starter. The bow keeps the upgrade path it already had; the
   owner may want to review that asymmetry. The apprentice models recolour the originals' geometry;
   their shots reuse the originals' sounds.
5. **Durability ×10 (owner).** Every weapon's ceiling is ten times higher (bow 1,200, Besta 1,200,
   Bacamarte 1,400, others 1,500–1,600). Migration 1013 scales existing instances once, keeping their
   wear ratio. A shot still costs 1 point and a repair 1 TC per 10 missing points, so the cost per
   shot is unchanged; repairs are just ten times rarer.
6. **The claw slot.** An explorer may hold no weapon (`UNARMED`, wire `UNARMED_SLOT` = 255) and fight
   with the dinosaur's natural attack alone. The shot that breaks a weapon puts it away; a broken
   weapon cannot be armed until it is repaired, and a belt reload keeps the choice of holding nothing.
   The server's existing fallback (a ranged request becomes the mount's strike in reach) is unchanged.
7. **Client.** The quick bar gains a claw slot before the two weapons. Auto-Farm searches around the
   explorer, may hunt several species nearest first, strikes with the dinosaur in reach and shoots
   beyond it, collects its drops when asked, and skips targets it cannot reach. All of it only sends
   ordinary intents; the server decides every outcome.

## Consequences

- Clients and servers must ship together (wire 1.22). The outfit branch also claims migration 1013;
  whichever merges second renumbers.
- Casa da Montaria can sell any species line through the existing ownership path; prices are not part
  of this change.
- Body capsules are the `fit_body_capsules` fits of the published models (one per form). Masses stay
  at 300/450/640 kg and 420/640/900 kg: the model volumes at Ankylosaurus density (up to 2330 kg)
  would let the Triceratops shove every other body, which the brief rules out.
