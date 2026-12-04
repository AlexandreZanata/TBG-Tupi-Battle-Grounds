# PvP death loot (ECO06)

Decision: [ADR-0041](../decisions/ADR-0041-life-and-justice.md) §9. Values **Proposed**.

## What drops

When another explorer kills an explorer, the authority settles the death in one transaction (`life::seize`):

1. It records the death on the victim: which life ended and who won.
2. Nothing drops if any of these holds:
   - the victim's goods are **protected** (a looted death in the last 10 minutes);
   - both characters belong to the **same account**.
3. Otherwise it counts the victim's eligible units: stackable **materials** (category `Resource`), unreserved, in the bag.
4. It takes `min(10, ⌊10 % of eligible units⌋)`, from the largest stacks first (deterministic).
5. It moves them into escrow (`death_loot`, `death_loot_goods`), one escrow per death (unique by victim and life), and protects the victim for 10 minutes.

**Never looted:** weapons, mount gear, other equipment, consumables, Tupi Coins, dinosaurs, the vault.

## Claiming

- **The winner alone** sees the escrow in their life view for **30 s** and claims it (`LifeAction::ClaimLoot`). Claiming moves the goods into the winner's bag in one transaction with a receipt. A full bag refuses the claim and keeps the escrow.
- **After 30 s** a sweep returns the goods to the victim's bag. If the victim's bag is full, the escrow becomes claimable by the victim for 7 days.
- Goods are conserved: victim → escrow → winner or back to the victim.

## Farming defenses

- 10-minute protection after a looted death;
- no loot between characters of one account;
- at most 10 units per death.

Reopen if friends farm each other across accounts (ADR-0041 *Reopen when*).

## Code

[`persistence/life/loot.rs`](../../crates/tbg-world-server/src/persistence/life/loot.rs) · contract [`life_justice_pg.rs`](../../crates/tbg-world-server/tests/life_justice_pg.rs) (80 eligible units → 8 in escrow, refused to the victim, claimed by the winner).
