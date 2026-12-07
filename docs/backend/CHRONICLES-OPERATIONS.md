# Chronicles of the Frontier — operations

Operator notes for the server side of [ADR-0067](../decisions/ADR-0067-chronicles-of-the-frontier.md).
The contract is [C020](../contracts/C020-quests-and-events.md); the tables are in
[C015](../contracts/C015-persistence-and-migrations.md) (migration 1021) and the payout rules in
[C016](../contracts/C016-inventory-and-economy.md).

## Deployment order

1. Apply the backend migrations (`prepare_hunting` / the release path applies 1021). The migration is
   additive and backfills every existing character as campaign `optional`.
2. Ship the content that contains the campaign NPC (`resident-aruan` in `beginners-city`) **before or with**
   the server. Without it the first quest is accepted on admission but cannot be completed, because
   `Talk` answers `UnknownTarget` for an NPC that no settlement declares.
3. Ship the server and the wire 1.33 client together.

A server started against a database without migration 1021 keeps working; every explorer's journal is
`Unavailable` (intents answer `RuleRejected`, counted under `result="unavailable"`).

### The previous bundle must still load

`ops/origins/install-release.sh` migrates with the **new** binary against the **previous** release's content
(`migrate "$previous/content" migrate`), then rebinds the catalog, then migrates again. A new loader that
rejects the previous bundle stops the rollout after the database dump: the world is restored and keeps serving,
but nothing deploys. Release 0.9.4 hit this: the strict Chronicles quest schema refused the previous bundle's
two sample quests (`unknown field name`), and the watcher failed with `incompatible Origins database or durable
state` on every run. Bundles whose backend manifest revision is below 16 now load with no quests
(`content/loader.rs`, covered by `tests/previous_bundle_compat.rs`).

Before every release that changes a content schema, rehearse the installer's three database steps on a
disposable PostgreSQL with the previous release's content:

```bash
git archive <previous-release-commit> content | tar -x -C /tmp/previous
scripts/origins-db-fixture.sh bash -c '
  export TBG_ORIGINS_MIGRATOR_URL=$TBG_ORIGINS_TEST_MIGRATOR_URL
  old=$(sha256sum /tmp/previous/content/catalog.json | cut -d" " -f1)
  TBG_ORIGINS_CONTENT_DIR=/tmp/previous/content target/debug/tbg-world-server migrate
  TBG_ORIGINS_CONTENT_DIR=content target/debug/tbg-world-server rebind-catalog "$old"
  TBG_ORIGINS_CONTENT_DIR=content target/debug/tbg-world-server migrate'
```

All three must exit 0. The `tbg-backend-admin validate-content --content <previous>/content/backend` command
is a quicker first check of the same property.

## Runtime behaviour

| Item | Value (proposed) | Where |
| --- | --- | --- |
| Write-behind flush | every 2 s per dirty explorer; forced on drain and detach | `runtime/chronicles/tick.rs` |
| Crash window | at most one flush interval of non-economic counters | ADR-0067 §2 |
| Patch coalescing | one view per explorer per 250 ms, only on change | `tick.rs` |
| Spatial sampling | 500 ms, only explorers with a `reach_location` / `visit_building` quest open | `tick.rs` |
| NPC reach | 6 m, alive, same region, not in transfer | `runtime/chronicles/catalog.rs` |
| Interface acknowledgements | 4 per second per explorer | `runtime/chronicles/resident.rs` |
| Event inbox | 4096 events per tick; overflow is dropped and counted | `catalog.rs` |
| Load retry | 2 s after a failed hydrate | `tick.rs` |

Claims and deliveries are never write-behind: they run on the identity worker pool in one transaction and
the explorer sees the result only after the commit. One economic request per explorer is in flight; other
Chronicles intents answer `Busy` meanwhile. A resident is not retired while a load, flush, claim or delivery
is outstanding.

New characters (account creation only) start in `beginners-city` with the campaign `pending`; dev
credentials (`issue_credential`) keep the capital spawn and an `optional` campaign.

## Metrics

All counters are aggregate; no player id, name or quest/NPC label is exported.

| Metric | Meaning |
| --- | --- |
| `tbg_origins_chronicles_accepted_total` | quests accepted (including the automatic first quest) |
| `tbg_origins_chronicles_claimed_total` | claims committed (`Applied`) |
| `tbg_origins_chronicles_coins_paid_total` | Tupi Coins minted by claims |
| `tbg_origins_chronicles_delivered_units_total` | item units handed to NPCs |
| `tbg_origins_chronicles_hook_calls_total` | hook calls whose kind no objective reacts to (early exits) |
| `tbg_origins_chronicles_hook_dropped_total` | events dropped because the inbox was full |
| `tbg_origins_chronicles_events_applied_total` | journal changes produced by events |
| `tbg_origins_chronicles_flushes_total`, `_flushed_rows_total` | write-behind batches and rows |
| `tbg_origins_chronicles_flush_failures_total` | flushes whose outcome was an error |
| `tbg_origins_chronicles_views_sent_total` | Chronicles views delivered |
| `tbg_origins_chronicles_results_total{result=...}` | intent results by `ChronicleResult` label |

## Runbook

- **`hook_dropped_total` grows:** a burst exceeded 4096 events in one tick. Progress for those events is lost
  (non-economic). Check for an event storm at a hook site before raising the bound.
- **`flush_failures_total` grows:** PostgreSQL rejected or lost a batch. The rows stay dirty and are sent
  again; persistent failures mean the database or migration 1021 is unhealthy.
- **Many `result="unavailable"`:** the migration is missing, or claims fail before commit. A claim with an
  unknown outcome leaves memory unchanged; the explorer's retry finds the committed claim row and answers
  `AlreadyDone` without paying again.
- **Many `result="stale"` / `"conflict"`:** clients are sending revisions out of order (normal after
  reconnects in small numbers; a steady rate points to a client bug). Each answer carries a full view.
- **An explorer reports a missing contract reward:** check `chronicle_claims` for
  `(character_id, quest_id, occurrence)` and the matching `monetary_issuance` with event key
  `chronicle:{character}:{quest}:{occurrence}`. Never insert claim rows by hand.

## Measured per-tick cost

`cargo test -p tbg-world-server --lib chronicles_tick_cost -- --ignored --nocapture` measures one pass over
200 explorers, each with an open kill quest receiving a reacting event and owing a patch. Numbers are
recorded in the handoff that ran them; rerun on the target host before changing any runtime constant.
