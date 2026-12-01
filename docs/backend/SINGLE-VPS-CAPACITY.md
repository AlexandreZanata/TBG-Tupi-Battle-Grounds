# TBG Origins — Single-VPS 1000 CCU Capacity Plan (`BE026`, `C024`)

## 1. Audited Production Host (`tupibg-vps` / `srv1387060`)

Measured live on `2026-12-01` via SSH audit:

| Resource | Audited Real Value | Notes / Headroom |
| --- | --- | --- |
| OS & Kernel | Debian 13 (`6.12.113+deb13-amd64`) | Modern Linux `epoll` + UDS |
| CPU | 4 vCPUs (`AMD EPYC 9354P 32-Core Processor`, KVM) | High single-thread IPC; shared worker pool required |
| Memory | 15 GiB RAM (`2.7 GiB` used, `12 GiB` available, `0` swap) | Ample headroom for Gateway + Worker A + temporary Worker B + PG 19 |
| Disk | 197 GiB root (`138 GiB` used, `51 GiB` free / `74%` full) | Tightest host constraint — strict backup & log retention required |
| Database | PostgreSQL 19 (local loopback / Unix socket) | Single authoritative DB |
| Edge Proxy | Caddy + Cloudflare | TLS termination + WS upgrade |
| Active Preview Load (`6a70c604`) | `tbg-origins` RSS `2.5 MB`, `6` residents, `0` delayed ticks, max tick `0.61 ms` | Huge headroom over 50 ms 20 Hz budget |

## 2. Reference 1,000-CCU Workload Definition

- **Topology**: `20` active regions x `50` players per region = **`1,000`
  concurrently active players** (with non-uniform hotspots up to 100 players in
  Capital).
- **Behavioral mix**:
  - `45%` farming & combat (`Farmer` / `Fighter`)
  - `20%` exploration & cross-region movement (`Explorer`)
  - `15%` marketplace search, listing, purchase (`Merchant`)
  - `10%` direct player trading (`Trader`)
  - `5%` crafting & NPC shops (`Crafter`)
  - `5%` quests, social, reconnects, slow clients (`QuestPlayer`,
    `SocialPlayer`, `Reconnector`, `SlowClient`)

## 3. Single-VPS Resource Budget Allocation (at 1,000 CCU + Rolling Deploy Peak)

| Component | Normal CPU | Normal RAM | Dual-Slot Rolling Peak RAM |
| --- | --- | --- | --- |
| Caddy + OS | <= 0.3 vCPU | <= 0.5 GiB | <= 0.5 GiB |
| Gateway (`1000` WS sessions) | <= 0.6 vCPU | <= 0.6 GiB | <= 0.6 GiB |
| World Worker A (`20` regions, shared pool) | <= 1.6 vCPU | <= 1.2 GiB | <= 1.2 GiB |
| World Worker B (candidate, brief overlap) | 0 | 0 | <= 1.2 GiB |
| PostgreSQL 19 (`shared_buffers=2GiB`, bounded pool) | <= 1.0 vCPU | <= 3.5 GiB | <= 3.5 GiB |
| **Total** | **<= 3.5 / 4.0 vCPU** | **<= 5.8 / 15 GiB** | **<= 7.0 / 15 GiB** |

## 4. Progressive Qualification Ladder

Capacity must never be assumed by linear extrapolation. Qualification steps:
`10 -> 25 -> 50 -> 100 -> 200 -> 500 -> 750 -> 1,000` simulated clients.

## 5. Honest Separation of Proven vs. Pending Capacity

- **Local in-process 1,000-player engine benchmark** (`capacity_benchmark.rs`):
  Measures real 20-region x 50-player simulation ticks, spatial-grid AOI
  projection reuse, and concurrent economic transactions on the local CPU.
- **Production single-VPS 1,000-CCU network + PostgreSQL qualification**:
  Requires an isolated staging/maintenance window running external
  `tbg-world-loadtest` drivers over TLS WebSocket against `tupibg-vps` with
  live PostgreSQL 19 persistence. Until that window executes, full network
  1,000-CCU capacity on `tupibg-vps` remains **Pending Production Window** (not
  claimed from in-process tests).
