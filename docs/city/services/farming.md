# Resource Farm

`resource_farm` serves the agriculture district. Iara, Bento and Rosa retain their original authoritative paths, item offers and server-checked exchange distance. The steward at the southern annex provides directions. Field geometry already places two distinct planted beds and a water barrel.

## Command and response

Future gathering should submit a stable node key and an operation ID. Return a real material grant, next availability tick and inventory revision. Orders can consume materials through the same delivery/quest infrastructure.

## Authority and permissions

Check the real position of the moving worker for barter. For a future crop action check the player and the node, its generation, cooldown and inventory capacity. The two authored bed centers are at local X −1.92 m and +0.31 m on the farm asset.

## Persistence and acceptance

Use one shared per-node generation and replenishment clock. Award a contested final harvest only once. A submitted request must not grant materials for a decorative crop while gathering is unavailable.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [farmers.rs](../../../crates/tbg-world-core/src/region/farmers.rs) · [farmers.rs](../../../crates/tbg-world-server/src/runtime/farmers.rs) · [farmers.rs](../../../crates/tbg-world-server/src/persistence/farmers.rs) · [commerce.py](../../../tools/assets/generators/explorer_city/commerce.py)
