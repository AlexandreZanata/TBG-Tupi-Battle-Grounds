# P09 — Regional passage and recovery

## Entry gate

P07–P08 have the isolated server, sessions, movement, persistence and
complete AOI scope verified. Apply C003, C005–C006, C009–C010, C015 and
C017–C018 in the [contract index](../contracts/INDEX.md).
[ADR-0010](../decisions/ADR-0010-local-region-handoff.md) defines the local
boundary and [ADR-0011](../decisions/ADR-0011-future-distributed-authority.md)
records the future distributed design.

## Work order

1. Trigger passage on authoritative entry into a configured portal.
   Revalidate the living character, combat eligibility, source ownership
   and destination admission before fencing. Reserve destination
   capacity and correctly account for source occupancy.
2. Implement the stable transfer ID and C017 location transaction.
   Serialize commit and terminal abort under the same lock, using
   revision checks and an atomic receipt. An uncertain commit keeps the
   source fenced and destination unpublished until durable resolution.
3. Switch active ownership once after the durable commit and request
   the destination `RegionBegin` and complete AOI view. Fence stale
   intents, writes and client baselines. Use the initial server-triggered
   motion path. Before exposing new pending/failure DTOs, revise C007
   and fixtures for the new wire profile.
4. Integrate revisioned checkpoints, drain and restart recovery. Restore
   committed location and identity from PostgreSQL. Record observed
   checkpoint age and failed writes separately. A disconnected or
   reconnecting character remains bound to the same durable result.

## Scoped verification and exit gate

Create `p09_handoff_contract` on an isolated PostgreSQL instance. Cover
known abort, delayed original writer after timeout, lost response after
commit, restart between commit and publication, duplicate transfer,
invalid/full destination, stale checkpoint, late session callback and
reconnect. Show that ownership and published presence never double and
that the destination baseline follows actual durable settlement.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-server --test p09_handoff_contract -- --test-threads=1
```

Observe both directions between the original regions and document the
local restart outcome. A deferred database case leaves the corresponding
gate pending. Scope remains a single process.
