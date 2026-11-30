# P06 — Rust foundation, simulation and protocol

## Entry gate

P05 has 28 authored contracts. Use [C002–C007](../contracts/INDEX.md),
[C011–C014](../contracts/INDEX.md), [C026](../contracts/C026-validation-and-agents.md)
and [ADR-0005](../decisions/ADR-0005-origins-stack.md). Confirm the Classic
preservation and isolation gates. A material contract contradiction blocks
the affected implementation until it is resolved in the owning document.

## Work order

1. Create the root Cargo workspace, Rust pin and lockfile with only
   `crates/tbg-world-core` and `crates/tbg-world-protocol` as explicit
   members. Exclude `legacy/`, keep Classic intact and retain attribution.
   Pin dependencies justified by this phase. Later phases add the other
   three packages.
2. Implement the domain identity, revisions, leases and generation-aware
   handles from C003. Keep pure types and simulation in core. Pass time,
   seeded randomness and canonically ordered commands as inputs. Keep
   wire DTOs independent as required by C002 and C007.
3. Add a checked in-memory registry and author versioned files for
   `capital`, `outer-forest`, the mounted profile, creature and one
   attack. Document format, bounds and validate IDs, kinds, geometry and
   references. The pure core consumes checked values and does no path I/O.
4. Implement explicit fixed-step advancement, integer movement and static
   collision, spawn/despawn membership and signed cell indexing. Confirm
   negative coordinate and occupancy boundaries. Define passage geometry
   and attack data for P09/P10. The P06 runtime gate covers movement and
   world state only.
5. Implement and test the C007 v1.0 bounded codec and fixtures. Limit
   message size, row/field lengths and integer ranges before allocation
   or use. Reject unknown versions, wrong directions, stale sequencing
   and invalid envelopes at their owning boundaries. Document fixture
   exact bytes and stable IDs.

## Scoped verification and exit gate

Create the named integration fixtures in this phase before using these
commands. Use the repository root, the checked lockfile and the shared
compilation lock.

```sh
cargo metadata --locked --no-deps --format-version 1
cargo tree --locked -p tbg-world-core -p tbg-world-protocol
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-core -p tbg-world-protocol --lib
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-core --test p06_core_contract --test p06_content_contract -- --test-threads=1
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-protocol --test p06_wire_contract -- --test-threads=1
```

Record content rejection, deterministic tick ordering, movement/map/grid
boundaries and wire fixture results by invariant. The first two packages
must resolve without Classic, sockets, SQL or graphics in the pure core or
protocol. A deferred required check leaves its gate pending. Update docs
with the actual paths and results before stopping.
