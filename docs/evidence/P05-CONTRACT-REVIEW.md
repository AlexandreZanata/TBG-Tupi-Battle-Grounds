# P05 — Contract integration review

- The entry revision `b1c766a495754bb23a914be39393d3b247483bde` and Classic
  preservation reference `51daeee6b887759e6143a556703deed6939244b7` were
  checked in Git. The phase modifies Origins documentation only.
- Static review covered 36 documentation changes, 351 local links,
  all 28 contract templates, 181 unique invariant IDs, the acyclic
  prerequisite graph and eight P06–P13 specs. The catalog contains 22
  Accepted, four Draft and two Partially implemented contracts.
  `git diff --check` covers staged additions before committing.
- The integration review traced the authoritative creature lifetime to
  one defeat ID and beneficiary, a committed receipt from an identical
  retry, and a typed conflict from a changed tuple. A lost response leaves
  the receipt as the source of truth. An uncommitted event can be lost.
- The transfer review tracked capacity reservation, source fencing,
  location locking, receipt lookup after lock acquisition, and the
  commit-versus-abort race against the same expected revision. The abort
  itself advances the revision while keeping the durable source location
  so a delayed transfer does not silently win later.
- The real PostgreSQL, transport and runtime scenarios are planned
  evidence requirements in the execution specs. This review did not
  provision a database, compile or measure game behavior.

See the [phase report](../phases/P05-REPORT.md),
[contract catalog](../contracts/INDEX.md) and [roadmap](../ROADMAP.md).
