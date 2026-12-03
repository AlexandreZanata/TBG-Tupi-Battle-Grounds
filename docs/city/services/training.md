# Training Ground

`training_ground` serves the training district. Targets and range markers are visible. Their materials and meshes provide no training damage, rewards or stats.

## Command and response

Add a server-recognized practice actor with a bounded lifetime. Commands should use ordinary combat targeting and return owner-only hit, damage and drill summaries.

## Authority and permissions

Accept only practice targets inside the range. Validate weapon eligibility, firing cadence, distance and line of sight. Target hits cannot enter wildlife reward, loot or EXP issuance.

## Persistence and acceptance

Keep session aggregates transient unless the product adopts a durable leaderboard. Key accepted shots by the normal combat identity. Test repeated shots, range exit and zero currency/XP/drop changes.

The implementation must also satisfy the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). [region](../../../crates/tbg-world-core/src/region) · [hunting.rs](../../../crates/tbg-world-server/src/runtime/hunting.rs) · [reward.rs](../../../crates/tbg-world-server/src/runtime/reward.rs)
