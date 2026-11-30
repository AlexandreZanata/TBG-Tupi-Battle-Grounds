# C026 — Validation and agents

**ID** — `C026`

**Version** — 0.1.0

**Status** — Accepted

**Owner** — Phase executor, consolidated reviewer and project owner.

**Consumers** — Implementers and release reviewers.

## Scope

Define proportional work-front and consolidated checks, phase handoffs and
status semantics. Origins follows its own test contracts. Classic retains
its scoped validation workflow. This contract does not authorize deployment.

## Inputs and outputs

Inputs are phase scope, source revision, contract and invariant IDs, code
or documentation diff, environment, exact commands and actual results.
Outputs are scoped passes, failures or deferrals with evidence paths,
unresolved cases and the next gate in `docs/phases/STATUS.md` and
`docs/evidence/`.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C026-I01` | Tests for authority, durable effects, and interoperability identify the invariant and observable outcome. Mocked databases do not verify durability. Record explicit separate evidence for graphical, headless, native and web scopes. |
| `C026-I02` | Cargo and Trunk compilation use `/tmp/tbg-validation-$(id -u).lock` via nonblocking `flock -n -E 75` and at most two Cargo jobs. Document exit 75, missing lock or unavailable cache as deferred. |
| `C026-I03` | Work fronts perform the minimum useful checks. Consolidation runs the deduplicated affected selection once; repeat only after a relevant change or unresolved failure. Require owner authorization for the full suite or other heavy checks. |
| `C026-I04` | A contract may be marked Verified only with scoped evidence for implementation behavior. Design review, source inspection, builds, runtime tests and device observations report their own scopes. |
| `C026-I05` | Assign one writer for the same files at a time, preserve existing worktrees, and resume from recorded gates. Each phase stops at the owner-authorized boundary. |

## Limits and open decisions

The two-job build limit is current policy. Choose exact test filters,
targets and scenarios per implementation phase. Record the owner-approved
load ceiling where the relevant phase defines it.

## States and errors

Contract states are Draft, Accepted, Partially implemented, Implemented and
Verified. A design can be Accepted before its runtime exists.
Phase work records Ready, In progress, Implemented, Verified, Blocked or
Deferred as applicable. Failed results remain visible; an unresolved
predecessor gate blocks dependent work and permits independent work.

## Concurrency and security

Use the same lock across checkouts, reuse caches, leave active processes
alone and avoid worktree path overlap. Do not poll or bypass a busy lock.
Redact credentials, private data, host details and unnecessary logs before
recording evidence.

## Persistence and compatibility

Record versioned contract IDs, source SHA, branch, commands, environment,
fixture or target, results and limits. Old evidence retains its original
scope when a contract or implementation changes.

## Acceptance and evidence

A reviewer can map each phase exit check to source and actual evidence or an
explicit deferral. [P03](../phases/P03-REPORT.md) records documentation
validation. [Validation practice](../VALIDATION.md) describes local use.
Runtime evidence remains a task for the implementation phases.

## Planned implementation and evolution

Future per-crate focused checks, real PostgreSQL and WebSocket proofs, and
the separate desktop evidence matrix are specified by their phase specs.
P12 adds Origins CI only after runnable inputs exist.
