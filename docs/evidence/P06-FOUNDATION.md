# P06 — Origins foundation evidence

## Entry and dependency boundary

The worktree was on `phase/origins-foundation` at
`1ea000b263d80c7b31e2644cc9377d3b0cda3afe` when P06 began. The 28 contracts
were present, and the preserved upstream Classic source and annotated local
tag resolved to `51daeee6b887759e6143a556703deed6939244b7`.

`rustc --version` reported `rustc 1.99.0 (b940084d7 2026-09-28)`. The
[root manifest](../../Cargo.toml) lists exactly two workspace members.
`cargo metadata --offline --locked --no-deps --format-version 1` reported
those two members and their inherited license path.
`cargo tree --offline --locked -p tbg-world-core -p tbg-world-protocol`
resolved separate trees with direct dependencies Serde 1.0.229,
serde_json 1.0.154 and sha2 0.10.9 for core, and Serde 1.0.229 and
Postcard 1.1.3 for protocol. The resolved graph contains no Classic,
rendering, async runtime, transport or database package. The four direct
registry release checksums matched the [lockfile](../../Cargo.lock).

## Compilation and fixtures

The runner used a populated isolated Cargo registry cache for the
`--offline` runs. It acquired the shared host lock and limited Cargo to
two build jobs. These are the scoped commands from the repository root.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --offline --locked -p tbg-world-core -p tbg-world-protocol --lib
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --offline --locked -p tbg-world-core \
    --test p06_core_contract --test p06_content_contract -- --test-threads=1
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --offline --locked -p tbg-world-protocol \
    --test p06_wire_contract -- --test-threads=1
```

- The library check reported `Finished dev profile` for both packages.
- [Core fixtures](../../crates/tbg-world-core/tests/p06_core_contract.rs)
  reported `7 passed; 0 failed`. They exercise scoped handles and stale
  control (C003), deterministic fixed steps and explicit RNG (C004),
  movement, extents, closed collision, slide, overflow and detachment
  (C005, C011), signed grid cells, ordered complete membership, hysteresis,
  and occupant limits (C006), and authored creature placement (C013).
- [Content fixtures](../../crates/tbg-world-core/tests/p06_content_contract.rs)
  reported `7 passed; 0 failed`. They verify the exact digest, public
  ordinals, order, unique IDs, paths, byte and schema bounds, references,
  tuning, thin collision and reciprocal passage geometry (C005, C007,
  C011–C014, C016). The checked revision is 1 and the exact
  [manifest](../../content/catalog.json) SHA-256 is
  `8046346cb5a0548d7b5034577b46b26c5678e2529cfe647fcdd4045360c003e7`.
- [Wire fixtures](../../crates/tbg-world-protocol/tests/p06_wire_contract.rs)
  reported `9 passed; 0 failed`. The tests compare 22
  [exact hex fixtures](../../crates/tbg-world-protocol/tests/fixtures/v1.hex)
  for all v1.0 opcodes and both intention kinds. They reject invalid
  versions, directions, sizes, counts, scalar ranges, trailing data,
  wrong catalogs, stale sequencing and views lacking valid self state
  (C006, C007, C009).

`cargo fmt --all -- --check`, `git diff --check` and
`python3 scripts/refresh-content-catalog.py --check` passed.

## Classic preservation and publication preflight

The P06 tree delta has no files under `legacy/`, `archive/` or
`.github/workflows/`. Before publishing P00–P06, validated the seven
workflow definitions with `actionlint -shellcheck= .github/workflows/*.yml`.
Ran these scoped checks from `legacy/tbg-classic/`:

- `python3 scripts/test-ci-required-checks.py` reported 12 tests passed.
- `python3 scripts/test-ci-test-lanes.py` reported 17 tests passed.
  `python3 scripts/ci-test-lanes.py` reported the expected scopes.
- `python3 scripts/test-patch-notes.py` reported 6 tests passed.
  `python3 scripts/check-patch-notes.py --base 51daeee6b887759e6143a556703deed6939244b7`
  reported 13 notes, rules version 17 and fingerprint `3df52af730a4e914`.
- `python3 scripts/check-native-version.py --base 51daeee6b887759e6143a556703deed6939244b7`
  reported no shipped Classic desktop input changes.
- `python3 web/scripts/check.py` passed the static site checks.

The repository required the current branch to pass `check` for merge
to protected `main`. The explicit `TBG_CLASSIC_RELEASE_ENABLED` opt-in
was absent at preflight. These facts are separate from hosted workflow
outcomes, which are recorded on GitHub.

## Pending verification

P07 owns real WebSocket admission, server scheduling, the durable character
and PostgreSQL checks. P08 owns real client synchronization. Passage transfer
and combat runtime checks belong to P09 and P10. Linux, Windows and desktop
web presentation, Classic runtime smoke tests, capacity checks and Origins
hosted CI remain outside this verification scope.
