# P10 — Mounted PvE and durable reward

## Entry gate

P09 supplies authoritative movement and transfer, authenticated clients
and recoverable character state in real PostgreSQL. Apply C011–C016,
C018, C020 and C023 in the [contract index](../contracts/INDEX.md). The
scope is one mounted profile, one creature species and one targeted
attack.

## Work order

1. Activate the versioned mounted attributes, creature and targeted
   strike under C011–C014. Make authoritative range, cooldown, damage,
   death and respawn agree with the tick order and integer position
   rules. Consume the bounded AI budget and preserve normal return,
   leash and disconnect behavior.
2. Validate the authenticated actor, current epoch and owner, living
   target, region and ability state before resolving an attack. Keep
   effective threats visible. Before adding health/lifecycle fields or
   reward responses to the wire, amend C007's profile and fixtures.
   Preserve replaceable public views versus reliable private results.
3. Take the winner from the region owner's committed defeat event.
   Reserve bounded persistence capacity for eligible lethal resolution.
   Bind the stable defeat identity, beneficiary and exact normalized
   operation to the C016 receipt. Commit the wallet effect and receipt in
   the same PostgreSQL transaction and acknowledge only after commit.
4. Keep economy and location writes independent under C015. Resolve
   a lost commit response with the same request and receipt. A failed
   database write or an unrecoverable volatile event earns no confirmed
   grant. Provide minimal target, health, cooldown and reward feedback
   without client-side authority or a trade/inventory feature.

## Scoped verification and exit gate

Create `p10_combat_reward_contract` with real PostgreSQL and the
authority path. Exercise wrong region, invalid target, range/cooldown,
death once, reconnect or stale target, competing hits, a concurrent
receipt replay, changed payload, lost commit response and restart, old
checkpoint and database failure.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-server --test p10_combat_reward_contract -- --test-threads=1
```

Show an authorized mounted player defeating the creature and receiving
one confirmed durable result. Include the response-loss and replay
evidence from the committed receipt. Private balances stay out of AOI
rows. Mark real database proof pending when the fixture cannot run.
