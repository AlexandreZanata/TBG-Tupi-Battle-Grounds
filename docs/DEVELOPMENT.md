# Origins development

The root is in its architecture and contract stages. Origins does not
yet have a Cargo workspace, a runnable server, a client or a local database
setup. See the [P06 entry spec](phases/P06-RUST-FOUNDATION.md), [phase status](phases/STATUS.md), [architecture](ARCHITECTURE.md)
and [the stack decision](decisions/ADR-0005-origins-stack.md). Classic has
its own [development guide](../legacy/tbg-classic/LEGACY-README.md).

## Current checks

From the isolated Origins worktree, inspect the documentation and its
contract links. The following commands are available before the workspace
exists.

```sh
git status --short
git diff --check
rustup toolchain list
rustc +1.99.0 --version
```

Use [validation policy](VALIDATION.md) for check selection and evidence.
An installed compiler establishes toolchain availability only.

## Implementation handoff

- P06 creates the root Rust pin, explicit workspace membership and checked
  lockfile for core and protocol. Add versioned content fixtures with
  explicit IDs. Reference the owning invariant IDs in focused tests.
- P07 introduces the server and its isolated Origins PostgreSQL setup.
  Preserve independent configuration, credentials and database state.
  Development sessions require the explicit mode defined by the session
  contract and loopback binding. Keep operator endpoints private.
- P08 adds the Bevy client and permits the first desktop build and
  interaction checks. Use Linux as the reference and record Windows and
  browser evidence individually. A WASM compile does not verify rendering,
  input, session behavior or local prediction in a browser.
- P12 adds the real-protocol load generator. Record the workload, host,
  results and deferred acceptance limits. This work is independent of any
  Classic service.

Add actual build and run instructions with the corresponding implementation,
pin any additional build tool when it becomes part of the project, and keep
the commands scoped to the implemented target. Any Cargo or Trunk command
that compiles uses the shared nonblocking host lock and no more than two
Cargo build jobs. Keep Origins packages and assets outside the Classic
workspace.
