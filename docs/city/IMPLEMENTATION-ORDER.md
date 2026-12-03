# Implementation dependencies

1. Keep the live bank, stable and moving-worker transactions as integration references. Their existing private receipts and reach checks cover replay and context after movement.
2. **Done for the resource market (ECO02).** It is connected to the canonical inventory, the Tupi Coins ledger and a merchant treasury through [Universal NPC Commerce](../economy/NPC-COMMERCE.md). **The forge followed (ECO03):** refinement and components on the [Universal Crafting Core](../economy/CRAFTING.md). **Then the weapon workshop (ECO04):** individual weapons crafted, worn, upgraded and repaired on the same core ([individual equipment](../economy/EQUIPMENT.md)). Next: the mount artisan reuses those instances for saddles and armor, and mining in Ancient Highlands unlocks metallurgy and firearm crafting.
3. Connect quest acceptance and authoritative progression events. Those events can then support training statistics, the bestiary and collection unlocks without observing local animations.
4. Connect parties and guild membership before exposing expedition creation, invitations or group-specific event claims. Add player-market listings only with escrow, expiration and offline delivery in the same release.
5. Bind the existing occurrence and contribution services to the event board. Give gathering nodes an authoritative depletion/replenishment model and enable tavern benefits only after a concrete product rule defines their cost and effects.

Each step has a local completion condition in its [service contract](BUILDING-CATALOG.md). Enable individual capabilities after a native client can show a real committed result, a denied operation and a safe retry on the same backend. Other tabs remain informational.
