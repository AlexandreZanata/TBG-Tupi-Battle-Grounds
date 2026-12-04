# Weaponsmith Workshop and individual weapons (ECO04)

Weapons are individual goods: crafted at Gael's Weaponsmith Workshop, carried on the two-slot belt, worn by real shots, upgraded, repaired and stored in the bank, on the Universal Crafting Core. Decision: [ADR-0039](../decisions/ADR-0039-individual-weapons.md). Guide: [individual equipment](../economy/EQUIPMENT.md).

## Where to play

Ride to the crafts district of the capital, approach the **Oficina do Armeiro** and press **G**.

- **Fabricar:** pick a weapon and press **Fabricar**. The weapon appears on the belt, or in the bank vault when the belt is full, only after the workshop confirms.
- **Aprimorar / Reparar:** pick a carried weapon; the panel shows what it becomes and what it costs.
- **The quick bar:** keys **1** and **2** arm a belt position. Each slot shows the weapon's level and a durability bar.

## In the native Linux client

[Recording (104 s, at 2.5× speed)](media/origins-weaponsmith/weaponsmith-demo.mp4)

Stills:

- [the starter belt](media/origins-weaponsmith/belt-starter.jpg)
- [the craft quote](media/origins-weaponsmith/craft-quote.jpg)
- [the crafted crossbow](media/origins-weaponsmith/crafted.jpg)
- [an upgrade](media/origins-weaponsmith/upgrade.jpg)
- [after the hunt](media/origins-weaponsmith/hunt.jpg) and [its belt](media/origins-weaponsmith/belt-after-hunt.jpg)
- [the repair quote](media/origins-weaponsmith/repair-quote.jpg)
- [the history](media/origins-weaponsmith/history.jpg)
- [the bank](media/origins-weaponsmith/bank.jpg)

`scripts/origins-armory-demo.sh` staged a disposable world against a release `serve --dev` and PostgreSQL 19, and restarted the authority between scenes with the explorer moved.

- **Starting state:** the explorer is equipped like a newly onboarded one, with only the bound starter bow. Its bag holds 13 bone plates, 6 treated wood and 6 fiber rope.
- **Client:** the release client (pt-BR) ran on a private headless display.

| Scene | What the screen showed (authority values) |
| --- | --- |
| Start | Quick bar: `1 Arco` with a full durability bar, slot 2 empty. Card: "Equipada · 8 dano · 12 m · 0.8 s · Durabilidade 120/120". 0 TC. |
| Resource Market | Five bone plates sold to Davi: "Venda concluída: recebeu 60 TC · #1". These are the coins the workshop charges later. |
| Fabricar | Six weapons. Four firearms read "Aguarda uma fonte de minério no mundo". The warbow shows "Dano 10 · Alcance 14 m · Cadência 1,1 s · Recarga 0,7 s", with its missing feathers in red. |
| Craft | Besta Tupi (3 madeira trabalhada, 2 corda, 2 placas de osso, no cost). The card reads "Besta Tupi · Dano 8 … 120/120 · Feita por #1 · No cinto", "Fabricado: 1 × Besta Tupi · #1", and quick-bar slot 2 holds it at once. |
| Aprimorar | Both belt weapons with their quotes. Besta "+0 → +1 · Dano 8 → 9" for 2 placas + 1 corda + 5 TC (#2), then "+1 → +2 · Dano 9 → 10" for 10 TC (#3). The quick bar reads "Besta Tupi +2" and the wallet 45 TC. The next level shows its missing materials in red. |
| Reparar | Both weapons "Completa": "Durabilidade completa: nada a reparar". |
| Arm | Key 2 arms the crossbow: the ring moves, and the card reads "+2 · Equipada · 10 dano". |
| Forest | In the Capybara Lagoon the explorer engaged the forest creature (30 HP). Three shots of 10 damage defeated it, where the +0 crossbow needs four. The encounter paid +1 TC. Durability fell to **117/120**. |
| Restart, back at Gael | Still 117/120 after the drain and reconnect. Repair "Durabilidade 117 → 120" for 1 madeira + 1 corda + **1 TC** (#4). History #4–#1 with their costs. |
| Bank | "COM VOCÊ 2/2: Arco 120/120, Besta Tupi +2 120/120". Store: the crossbow moves to the vault and quick-bar slot 2 empties. Take: it returns, still +2 and 120/120. |

**At the end of the world, PostgreSQL held exactly two weapons:**

- **The starter bow:** origin `starter`, bound.
- **The crossbow:** origin `crafted`, signed "#1", upgrade 2, durability 120/120, `maintenance` 1, location `Inventory`.

**The operator report:** balanced, with no divergences. Minted 5,001 (the merchant seed plus the creature's 1 TC), fees 16 (5 + 10 + 1), treasuries 4,940 (Davi paid 60). Crafting created no coins.

**Notes on the recording:**

- **The `ArmWeapon` bug.** The first armed key press dropped the connection: the client's send path didn't register the new `ArmWeapon` intent. It was fixed (with a client test) and the client rebuilt before the scenes that follow; the recording is cut before the drop.
- **Fixed after recording.** History lines now name the service ("Aprimorada: Besta Tupi", "Reparada: …"), and the bag card's decimal mark follows the language ("0,9 s" in pt-BR). The stills predate both.
- **Arming after restarts.** Each scene restarts the authority, and a new login arms the first belt slot.

## Contract on PostgreSQL (two wire clients, real authority)

`scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server --test weaponsmith_pg -- --ignored` checks, on the release path:

1. **Conversion.** A development explorer's historical entitlement became seven bound `legacy` instances; converting again adds none.
2. **The armoury view.** Station `capital_armory`, batch 1, upgrades to +3, six weapon recipes with profiles, two of them available. The belt's cards are bound, origin legacy, 8 damage, 120 durability.
3. **Refusals.** A batch of two (`BatchTooLarge`), a firearm (`Unavailable`) and a stale catalog (`RecipeChanged`) consume nothing.
4. **A crafted warbow.**
   - With the belt full it goes to the vault: origin crafted, unbound, signed `#<id>`, 10 damage, 160 durability.
   - Its inputs are taken and the 10 TC fee is charged.
   - A replay returns the same receipt and leaves one crafted instance; another recipe at that revision is a `Conflict`.
5. **Upgrades.** Two upgrades keep the instance id and raise its damage to `upgraded_damage(8, 2)`. They cost 5 + 10 TC and 2 + 4 plates, and the next quote is 15 TC for 11 damage.
6. **Refused services.** Another player's upgrade of this weapon is `NotOwned`, and a full weapon is `NotDamaged`.
7. **The free starter repair.** A broken starter bow (0/120) is quoted at 0 TC with no materials, and the repair restores 120 with 1 repair.
8. **Real shots.** On foot in the meadow, armed by `ArmWeapon`, three applied shots hit capybaras: the first takes exactly `upgraded_damage(8, 2)` = 10. The authority pushes the belt at 117/120.
9. **Persistence.** After a clean shutdown PostgreSQL holds 117 (wear written in the drain). After the reconnect, the bank round trip keeps instance, level and wear. A service attempted at the bank is refused (`RuleRejected`).
10. **A paid repair.** Quoted at 1 TC, 120 durability and two materials; it leaves `maintenance` at 1.
11. **Reconciliation.** The ledger is clean, the minted supply unchanged, and there are 4 `crafting.completed` events for the player (1 craft, 2 upgrades, 1 repair).

Result: **1 passed** (17.6 s).

## Other checks

| Check | Result |
| --- | --- |
| `tbg-world-protocol` tests: wire 1.17, every fixture at the new minor, largest armoury and bank views ≤ 20 KiB, belt and arming bounds, unique cards | ✅ |
| `tbg-world-core` `eco04_individual_weapon_contract`: upgraded damage, wear per shot, broken refusal, two instances of one model, reload keeps wear, repair restores | ✅ |
| `tbg-world-core` lib and the ranged, loadout, PvP, p10 combat, content, handoff and city contracts | ✅ |
| `tbg-world-backend` lib and the six CI suites (content pack with the armoury recipes) | ✅ |
| CI binary checks (server, edge, admin, load client), `tbg-world-server` and `tbg-world-client` unit tests | ✅ |
| PostgreSQL, each on its own fixture: `frontier_forge_pg`, `resource_market_pg`, `tupi_coins_pg`, `preview_accounts` (onboarding mints the starter bow instance), `p10_combat_reward_contract`, the vault and mount-experience library tests | ✅ |
| `backend_migrations_pg` | ❌ already failing before this branch: it still expects only migrations 1004–1006 and three regions. Not in CI and not changed here. |
