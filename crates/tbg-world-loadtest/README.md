# Origins local load harness

Run this against an isolated Origins server and database. The harness uses
the standard development handshake and one distinct character per token file.
Create the files using the same runtime database as `tbg-world-server serve
--dev`.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo build --locked -p tbg-world-loadtest --bin tbg-world-loadtest

umask 077
token_dir="$(mktemp -d)"
for bot in {1..8}; do
  /data/tbg-origins-af-target/debug/tbg-world-server issue --dev "$token_dir/$bot.hex"
done

/data/tbg-origins-af-target/debug/tbg-world-loadtest \
  --endpoint 127.0.0.1:8787 --token-dir "$token_dir" \
  --clients 8 --seconds 45 --seed 12 --scenario spread --distribution split
```

Run the correctness gate first with the disposable PostgreSQL 19 fixture.
Remove the development token files after the isolated run. The harness reads
a literal numeric loopback endpoint and always uses `/ws`. It accepts one to
25 clients for one to 60 seconds, including the admission ramp. A 350 ms
interval between joins respects the shared loopback admission budget. A
normal bot offers up to five intentions per second and waits for the
previous reliable result. The final report contains aggregate counts and
nearest-rank payload percentiles over complete one-second windows after
each connection's first valid view. These client windows describe observed
complete application envelopes. With slow readers they describe bytes the
bots consumed, so use private server metrics for actual sends.

| Scenario | Route |
| --- | --- |
| `spread`, distribution `capital` | Seeded west, north and south corridor roles in the capital. |
| `spread`, distribution `split` | Alternating roles remain dispersed in the capital or traverse the forest gate. A subset of forest travellers targets the local creature through normal combat intentions. |
| `concentrated` | Move within 6.5 m on either side of the capital arrival pad. |
| `passage` | Use the authored gateways between the two regions and record actual region changes. |
| `reconnect` | Play in the capital, then reconnect once in a second paced round with the same credentials. The window must include the initial admission ramp, five-second reset window, one-second disconnect and at least a second after the last rejoin. |
| `slow-reader` | Every fourth bot reads one frame per 750 ms and acts as an observer. Other bots keep their normal movement and read cadence. A close is counted separately from healthy transport failures. |

## Future workload profiles

The local caps apply to all five scenarios. The proposed 50-connection
profile assigns 25 capital and 25 forest roles. The 200-connection profile
assigns 50 roles to four independently measured region groups with tested
authority and admission budgets. Neither profile is enabled by this tool.
For 1,000, 5,000 and 10,000 connections, define the necessary regional
topology and group placements first, then select independent load hosts,
pace each admission lane, and record outcomes per declared concentration
and distribution. The local result supplies no capacity claim for those
profiles.
