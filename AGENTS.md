# AGENTS.md — TBG Origins

TBG Origins is a desktop-first multiplayer RPG in one
logical world. Ship a small, playable Technical Preview with authoritative
Rust simulation and measured operating costs. Start at the [roadmap](docs/ROADMAP.md)
and [phase status](docs/phases/STATUS.md), then read the applicable
[contracts](docs/contracts/INDEX.md) and ADRs.

- Work on the authorized phase in the existing local migration branch or an
  isolated derivative. Keep other worktrees, reports and Git history intact.
  Never push, publish, merge, or modify production, DNS, public services,
  installations, branch protections, live data or credentials from this
  migration. Record scope changes as owner decisions and ADRs.
- Keep TBG Classic and its MOBA workspace under `legacy/tbg-classic/` and
  obey the [Classic scope](legacy/tbg-classic/AGENTS.md) when working there.
  Treat the root `archive/` as read-only. Keep Classic code, state, accounts,
  runtime paths, licenses and release identity separate from Origins according
  to [C027](docs/contracts/C027-legacy-preservation.md).
- The Origins server owns identity, position, combat, rewards, and
  economic changes. Clients send intentions. Keep the core free of SQL,
  network I/O, rendering and wall-clock access. Validate size, ownership,
  sequencing and limits at trust boundaries. Keep secrets and player data
  out of Git and logs. Development credentials are explicit, loopback-only
  and disabled by default. Never acknowledge an economic effect before
  durable commit.
- Use the applicable [contract](docs/contracts/INDEX.md) before changing
  behavior and cite its invariant IDs in focused tests. Record values as
  proposed until measured and reviewed. Keep code, comments, docs and
  commits in English and owner-facing phase reports in Portuguese.
- Follow the [AI-first modular architecture](docs/AI-FIRST-ARCHITECTURE.md)
  policy: one cohesive responsibility per module, no god files, semantic
  `<domain>/<concern>.rs` naming with stable `mod.rs` façades, and a `//!`
  responsibility header on line 1 of every Rust file.
- Follow the [performance rules](docs/perf/RULES.md) in every change to a
  frame, tick, render or asset path. Build client modules on the frame core
  `crates/tbg-world-client/src/perf/`: systems that idle cost nothing, write
  only what changed, read one clock and never block the frame. Ultra's
  picture is never the budget. Land such a change with interleaved before
  and after captures and a passing `scripts/check-frame-rules.py`.
- The [foundation evidence](docs/evidence/ORIGINS-FOUNDATION-REPORT.md)
  records the verified preview scope and outstanding checks.
- Use the [validation policy](docs/VALIDATION.md). Share the nonblocking
  host compilation lock and use at most two Cargo jobs. Separate design,
  implementation and verification. Record the exact commands, results
  and deferrals at handoff. Coordinate file ownership before parallel work.
- **Desktop first (owner decision, 2026-12-03).** Develop, build, install and
  validate the native Linux and Windows game. Linux is the visual reference
  for appearance, input and motion. Record evidence for each native target.
  Browser game development, WASM/Trunk builds, browser playtests and web
  game releases are deferred until the owner declares the desktop game
  complete and explicitly opens the web phase. Earlier browser acceptance
  entries are historical. Mobile is outside this milestone.
- Produce visual assets through the Asset Factory. Follow the
  [asset contracts](docs/assets/CONTRACTS.md) and
  [asset status](docs/assets/STATUS.md), change recipes and templates
  instead of limits, and inspect real Blender renders and Asset Lab
  captures before claiming a visual result.
- TBG Classic is frozen and its automation is archived under
  [ADR-0014](docs/decisions/ADR-0014-origins-only-ci.md). Leave
  `legacy/tbg-classic/` unchanged.
