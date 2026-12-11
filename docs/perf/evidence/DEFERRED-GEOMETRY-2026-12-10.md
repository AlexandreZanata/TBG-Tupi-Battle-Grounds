# Geometry with a bounded GPU upload budget

Native Linux validation on the reference RTX 4060 Laptop (Vulkan). Base tree
`26f681bd384bf183506560ec0a9089348eed62af`, catalog 36. The public `0.9.6.4.1`
preview has the same source tree. The `0.9.6.3.1` preview supplied the unlimited
upload control. The local candidate used the `0.9.6.4.1` package assets and
server and a release build with the specialization retry fix.

## Cold scenery

A Brontosaurus with its saddle was seeded in a disposable PostgreSQL world,
8 m inside each Explorer City road boundary. Native 1280 × 720 XWayland captures
were taken on a private GPU-presented compositor, after the allocation log was
quiet and while the rider was still at the original coordinate. The failing
build also showed missing terrain on Xvfb. An image probe measured the largest
connected patch of background colour inside a fixed area around the rider.

| Build | East | West |
| --- | ---: | ---: |
| Unlimited control | 3.40% | 2.00% |
| Budgeted preview | 41.28% | 64.10% at the seam in the Xvfb route probe |
| Budget and specialization retry | 1.51% | 0.29% |

The problem in the budgeted preview outlasted the upload backlog. An entity
could become visible before its `RenderMesh` descriptor was prepared, then miss
its change-driven specialization. The main, prepass and shadow systems now use
their existing per-view retry queues when that descriptor is absent. This keeps
the 24 MiB soft upload allowance and preserves the authored material and mesh.

## Verification

- `flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-release-0963-1000/target cargo build --release --offline --locked -p tbg-world-client --bin tbg-world-client` succeeded.
- `cargo fmt --all -- --check`, `git diff --check`, `python3 scripts/check-frame-rules.py`, and `python3 scripts/refresh-content-catalog.py --check` passed.
- The disposable-world road probes independently check travel and camera continuity. Xvfb captures verify function and are excluded from frame timing.
- GitHub Actions run `48674638224` was cancelled before publication. The stable public channel and its server receipt remained at `0.9.6.2`.
