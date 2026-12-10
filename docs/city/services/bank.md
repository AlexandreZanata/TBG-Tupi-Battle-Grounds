# Explorer Bank

`explorer_bank` serves the commerce district. The Forest Sawmill, Basalt Quarry, Highland Iron Mine and Vinewood Field Post also open the character's personal vault. The vault opens a private view of carried and stored material stacks, weapons and Tupi Coins. The server applies revision-checked deposits and withdrawals.

## Command and response

Keep the existing view, deposit and withdraw commands. Add generic item-instance custody or purchasable capacity only when their ownership model and price have an approved rule. Return the existing private vault result and both post-commit quantities.

## Authority and permissions

Authorize the character's living lease within reach of an available bank counter and apply the existing rules for each reputation. Verify carriage and storage capacity, actual balance and item ownership. Preserve a legal equipped weapon after changing its carriage mask. See the [personal vault contract](../../contracts/C016-outpost-vault.md).

## Persistence and acceptance

Lock the player’s vault, inventory and wallet consistently. An expired or repeated request must never duplicate a stack, weapon or coin. Competing withdrawals of the final unit must yield one applied receipt and one stale or rejected response.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [vault.rs](../../../crates/tbg-world-protocol/src/vault.rs) · [vault.rs](../../../crates/tbg-world-server/src/runtime/vault.rs) · [mod.rs](../../../crates/tbg-world-server/src/persistence/vault/mod.rs) · [storage.rs](../../../crates/tbg-world-backend/src/storage.rs)
