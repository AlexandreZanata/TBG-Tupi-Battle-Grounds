# Active player handoff on Linux

Two external WebSockets stayed connected while separate processes exchanged ownership of one PostgreSQL database. Each player received one `Welcome`, one `RegionBegin` and one accepted result for each of four sequenced steering inputs. Both kept their initial public epoch (1), entity (10 or 11) and entity generation (1). An additional login submitted while admissions were held received snapshots after the switch. A pending read-only session authentication returned HTTP 204. [Recorded observations](fixtures/ACTIVE-SESSION-HANDOFF.json)

The Linux release binaries came from source `90afbe3c`. SHA-256 was `f03c79360c674194cc925d4a3031d9f2db8cbc7be5fe1e49f329824b50b57355` for the authority and `f231aa0f976a34e8989d1d4cf01547d249df1192341d924f08f59f4069c47720` for the gateway. Both slots used the same four-region catalog and wire 1.10. The game ran in protected preview mode behind the gateway on loopback. The local database and issued credentials were disposable.

| Fault or operation | Observed result |
| --- | --- |
| The candidate accepted one resume ticket and its second private attachment was refused | The other ticket remained outstanding. The candidate stayed paused. All checkpoint rows matched the sealed source. A fresh predecessor process restored both players from the original image. |
| A private channel closed after a successful resume acknowledgment | The candidate refused activation. The gateway reattached the held sessions to the selected process and that process subsequently activated. |
| The candidate activated, but its first acknowledgment was lost | The gateway preserved its durable choice of B, rejected a stale return to A and completed a repeated switch to B. |
| A player sent an intent during the second pause | Both public players received one result for each sequence from 1 through 4. No duplicate welcome, region introduction or receipt appeared. |
| New account and gameplay traffic arrived during the pause | The HTTP request and third login remained pending through the deliberate 120 ms hold. Both completed after activation. |
| Player and durable state after resumption | Both original players' location revisions advanced from 2 to 3. Their respective region and experience values stayed intact. The database held three characters. |

The final run took 753 ms from the second seal acknowledgment through validation of the third login and both players' fourth receipts. Across the entire two-transition scenario, the largest gaps between public snapshots were 706.9 and 707.0 ms. These are observations of one run with deliberately injected failures. The test used actual server and gateway processes, binary WebSockets and PostgreSQL. Its private Unix relay injected the named faults. This fixture does not measure public TLS, rendered animation, wide-area latency or a host outage.

## Reproduction

From the repository root, supply the compiled Linux binaries and the shipped content directory. The command starts a private PostgreSQL fixture and removes it when finished. Output contains only statuses, aggregate timing and synthetic character rows.

```bash
scripts/origins-db-fixture.sh python3 ops/origins/tests/hot_handoff.py \
    /path/to/release/tbg-world-server /path/to/release/tbg-world-edge content
bash ops/origins/tests/rehearse_controller.sh
```

The second command killed a real lock-owning controller and ran the production recovery function against four journal states. It used recorded service and socket operations. After stopping A or partially staging B, the recovery chose A. After the durable B decision or after B had begun serving, it chose B. Separate PostgreSQL coverage exercises the runtime's consumed-image receipt and private channel reattachment. [Player fixture](../../ops/origins/tests/hot_handoff.py) · [Controller fixture](../../ops/origins/tests/rehearse_controller.sh) · [Runtime contract](../backend/LIVE-AUTHORITY-HANDOFF.md)

## Isolated VPS check

The same binaries ran on the public host in a separate, temporary PostgreSQL 19 cluster with three synthetic characters and loopback-only endpoints. Two existing connections retained their actor generation and epoch. Each received four distinct successful command results. A third connection received snapshots, and a queued account check returned HTTP 204. The partial restore returned to the original authority. During the subsequent switch, failure injection broke a private attachment and discarded the activation acknowledgement. The interval from sealing to the completion of the resumed checks was 774 ms. The largest intervals between published snapshots were 734.5 and 734.8 ms. The public database and game service were outside this drill. [Recorded results](fixtures/ACTIVE-SESSION-HANDOFF-VPS.json)

## Wire 1.10 to 1.11 with an active player

An isolated Linux rehearsal ran the official v0.5.0 gateway and authority against disposable PostgreSQL. A player registered a key over HTTP, selected Relic Scout and entered over wire 1.10. With one public WebSocket connected, the candidate installer’s promotion routine returned 75. That same socket then completed five steering intentions through sequence 5. Its last snapshot placed the player at (60, 0) cm in the Outpost.

After the player left, the new gateway sealed authority A through the existing private ABI. The database migration rebound the old catalog to the candidate catalog. The gateway then activated authority B with `COLD` and reported `OK serving b peers=0 frozen=0 attached=0`. A probe using the candidate catalog and a reserved credential received the wire 1.11 `AdmissionDenied` response. The player logged in again over HTTP with the original key and received a complete 1.11 snapshot. The final 1.10 snapshot, first 1.11 snapshot and persisted location all agreed on (60, 0) cm. World 1, character 1, Relic Scout, the starter mount, HP 100, XP 0 and wallet revision 1 were preserved.

The candidate SHA-256 prefixes were `014c0d2ff4ee` for the authority and `70544507bc61` for the gateway. The rehearsal used real processes, HTTP, WebSockets and PostgreSQL. Local process and admission controls stood in for systemd, Caddy and the host firewall. All fixture containers, networks and volumes were removed. [Release probe](../../ops/origins/release_pull_probe.py) · [Promotion controller](../../ops/origins/live-authority.sh)
