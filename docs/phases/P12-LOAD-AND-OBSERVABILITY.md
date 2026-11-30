# P12 — Observability, load harness and Origins CI

## Entry gate

The vertical slice and critical session, authority, handoff and reward
correctness have evidence. Follow C006, C008 and C024–C026,
[performance budgets](../PERFORMANCE-BUDGET.md) and the
[Classic release audit](../migration/RELEASE-RISK.md). Use only Origins
loopback and isolated test data.

## Work order

1. Add `crates/tbg-world-loadtest` as the fifth workspace member. Connect
   through real WebSocket, ordinary local development credentials and the
   same input and replication paths as the client. Parameterize client
   count, duration, seed, distribution and scenario. Keep credential
   handling private and reject non-loopback targets for this harness.
2. Prepare distributed movement, concentrated admission, passage,
   reconnect and slow reader scenarios. Configure future 50/200 profiles
   and design notes for larger 1,000/5,000/10,000 distributed profiles
   subject to a different authorization and topology evidence.
3. Surface private bounded metrics and capture tick processing versus
   lag, AOI, queue depths, replacement, traffic, RTT, rejected work, DB
   timing and failures, CPU and RSS. Document the actual hardware,
   config, seed, command and budget context.
4. Extend the Origins workflow introduced by
   [ADR-0014](../decisions/ADR-0014-origins-only-ci.md) with the real
   package paths this phase adds, cheap documentation checks and isolated
   integration credentials. Keep the required `check` status fail-closed
   and leave the archived Classic automation untouched. Verify that
   representative Origins changes map to the intended lanes without
   triggering experimental deployment.

## Scoped verification and exit gate

Add `p12_load_contract` for configuration constraints, real-wire
admission and a small functional scenario. A functional assertion is a
correctness check. The single authorized capacity measurement is limited
to 25 bots for 60 seconds after the correctness gate and only when
appropriate resources are available.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-loadtest
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-loadtest --test p12_load_contract -- --test-threads=1
```

When the binary exists, record the exact authorized local run command,
artifact/config identity and sample count. Compare measured tick
processing with p95 < 20 ms/p99 < 35 ms at the stated 20 Hz target,
retaining delay separately. Publish evidence or an exact deferral and
preserve scenario limits in all conclusions.
