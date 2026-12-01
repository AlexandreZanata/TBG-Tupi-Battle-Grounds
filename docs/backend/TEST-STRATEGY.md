# TBG Origins — Backend Test & Validation Strategy (`BE025`, `C026`)

## 1. Validation Policy Alignment (`AGENTS.md` & `docs/VALIDATION.md`)

All local compilation and test commands run sequentially under the shared host
lock with bounded Cargo parallelism:

```bash
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo test -p tbg-world-backend --test integrity_and_concurrency
```

## 2. Test Layers

1. **Declarative Content & Asset Cross-Validation**:
   - `tbg-backend-admin validate-content --content content/backend --assets assets/registry.json`
   - Verifies SHA-256 manifest digests, item/loot/shop/recipe/quest/creature
     cross-references, non-negative bounds, and that every `visual_asset_id`
     resolves in `assets/registry.json`.
2. **20-Scenario Integrity, Concurrency & Fault-Injection Suite**
   (`crates/tbg-world-backend/tests/integrity_and_concurrency.rs`):
   - Marketplace two-buyer race on last item
   - Simultaneous trade double-offer of same unique weapon
   - Attempting to spend reserved wallet funds
   - Full inventory reward spillover to bounded pending box + full pending box rejection
   - Duplicate kill-reward replay idempotency
   - Retry after commit with lost response (same payload replays receipt; altered payload fails with `IdempotencyConflict`)
   - Crafting failure atomic rollback (zero partial input/coin loss)
   - Disconnect during direct trade (`Active`/`Locked` releases escrow; `Committing` commits or rolls back cleanly)
   - Purchasing an expired marketplace listing rejected cleanly
   - Session takeover invalidating old queued commands (`session_generation` fence)
   - Stale worker (`owner_generation`) write/snapshot/routing rejection
   - Interrupted rolling handoff & `deployment_journal` crash recovery + forward-generation rollback
   - Simulated PostgreSQL unavailability failing closed with zero phantom currency/item minting
   - Mini-boss spawn counter preserved across compatible `RegionSnapshot` worker upgrade
   - NPC shop price revision mismatch rejected
   - Live content candidate staging, safe-boundary activation, and audited rollback
   - Audited admin token grant + suspension enforcement
   - Postcard domain protocol round-trip + oversized frame / version mismatch / trailing byte rejection
   - Combat two-phase consumable settlement boundary (failed consume aborts buff/heal)
   - Full `reconcile_economy()` assertion after every scenario (0 negatives, 0 ledger drift, 0 duplicate instances)
3. **1,000-Player 20-Region Local Capacity Benchmark**
   (`crates/tbg-world-backend/tests/capacity_benchmark.rs`):
   - Simulates `20` regions x `50` active players = `1,000` concurrent players
     with spatial-grid AOI projection reuse and realistic workload mix (`45%`
     farm/combat, `20%` explore, `15%` market, `10%` trade, `5%` craft, `5%`
     social/reconnect), recording real tick p50/p95/p99, economic tx p50/p95/p99,
     and verifying `reconcile_economy()`.
4. **Live PostgreSQL 19 Integration (run under `scripts/origins-db-fixture.sh`)**:
   - `tests/backend_migrations_pg.rs` applies the preview migrations, then
     `1004–1005`, re-runs them as a no-op and refuses a drifted checksum and a
     database without the preview schema.
   - Not covered yet: the `region_ownership` fenced `UPDATE` (it has no
     caller) and concurrent migrator lock ordering.
5. **External Network Loadtest Qualification (`tbg-world-loadtest`)**:
   - Progressive ladder `10 -> 25 -> 50 -> 100 -> 200 -> 500 -> 750 -> 1000`
     across all 10 bot profiles (`profiles.rs`), executed strictly against an
     isolated target during an owner-approved window.
