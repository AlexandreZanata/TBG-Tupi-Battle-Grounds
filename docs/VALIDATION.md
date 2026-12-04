# Origins validation

**Desktop milestone (owner decision, 2026-12-03).** Game-client validation
targets native Linux and Windows. Defer WebGL, WASM, Trunk and browser game
validation until the owner explicitly opens the web milestone. Historical
browser acceptance lists do not trigger work during the native milestone.

[C026](contracts/C026-validation-and-agents.md) defines the workflow,
evidence fields and status semantics. The existing
[Classic validation policy](../legacy/tbg-classic/docs/VALIDATION.md) continues
within Classic.

## Hosted CI during beta

The required `ci / check` gate runs the three fast lanes defined in
[ADR-0017](decisions/ADR-0017-beta-ci.md). Record phase-specific client,
database and runtime acceptance with the local fixture commands below.
The owner will authorize heavy hosted verification when the game leaves
beta and enters release.

## Documentation work

Run `git diff --check` and review the contract index, relative links,
cross-contract inputs, invariant IDs and state vocabulary. Record the diff
and checks. For P03–P05, review documents without compiling Rust or Trunk.

## Implementation work

Once the relevant packages and fixtures exist, a local work front runs only
the appropriate formatting and cached scoped check. The phase spec records
the exact command, package, target and features before execution. Cargo and
Trunk compilation use the same nonblocking host lock
`/tmp/tbg-validation-$(id -u).lock` and at most two Cargo jobs. A busy lock
(exit 75), unavailable lock or unusable cache is a documented deferral.
Consolidation deduplicates relevant tests and runs their union once. The
owner authorizes full suites, packaging, broad load tests or other heavy
checks separately.

The [P13 command and evidence matrix](evidence/ORIGINS-FOUNDATION-REPORT.md)
identifies the verified input revisions and the remaining gates. Reuse
unchanged scoped evidence across documentation commits.

Use real isolated PostgreSQL for claims about durable sessions, transfers,
checkpoints and rewards. Use actual clients and a real server for
multiplayer and record Linux, Windows and desktop browser behavior
separately. A static or headless observation supports only the scope it
exercised. Record evidence under `docs/evidence/` with source SHA, target,
fixture or scenario, commands, results and outstanding checks. Exclude
credentials, personal data and large logs.
