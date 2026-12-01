# TBG Origins — Performance Budget & Proposed SLOs (`BE026`, `C024`)

All targets below are **Proposed** operational targets for the 1,000-CCU
single-VPS qualification gate.

## 1. Simulation & Replication Targets

| Metric | Proposed Target | Rationale |
| --- | --- | --- |
| Region tick rate | `20 Hz` (`50 ms` nominal step) | Matches `C004` simulation cadence |
| Region tick processing latency | `p95 < 20 ms`, `p99 < 35 ms` | Leaves >= 30% CPU margin per 50 ms frame |
| Snapshot replication cadence | `10 Hz` (`100 ms`) | Matches `C006`; shared AOI projections |
| Delayed ticks under steady 1000 CCU | `< 0.5%` of total ticks; `0` runaway lag | Prevents simulation backlog collapse |
| Per-session outbound WS queue | Bounded (`64` snapshots / `128` domain frames) | Slow clients drop stale snapshots or disconnect cleanly |

## 2. Persistence & Economic Transaction Targets

| Metric | Proposed Target | Rationale |
| --- | --- | --- |
| Economic transaction latency | `p95 <= 100 ms`, `p99 <= 250 ms` | Responsive shop, trade, market, craft |
| Marketplace paginated search | `p95 <= 80 ms`, max page `50` rows | Indexed queries only; no full table scans |
| Economic invariants | `0` negative balances, `0` duplicated unique items, `0` ledger imbalances | Mandatory zero-tolerance invariant |
| PostgreSQL connection pool | Bounded (`max 32` per worker, `64` total during dual-slot overlap) | Protects 4-vCPU host from context-switch thrash |
| Argon2id auth concurrency | Bounded semaphore (`max 4` concurrent hashes) | Prevents auth floods from starving 20 Hz ticks |

## 3. Operations & Rolling Deploy Targets

| Metric | Proposed Target | Rationale |
| --- | --- | --- |
| Per-region rolling handoff pause | `< 250 ms` | Unnoticeable brief freeze without session drop |
| Client reconnect / resume time | `< 5 s` | Fast recovery on transient network drop |
| Total VPS memory at dual-slot peak | `< 70%` of host RAM (`< 10.5 GiB` on `15 GiB` VPS) | Zero swap, zero OOM killer risk |
| Disk headroom floor | Keep `>= 20 GiB` free on `/` | Prevents PostgreSQL WAL exhaustion |
