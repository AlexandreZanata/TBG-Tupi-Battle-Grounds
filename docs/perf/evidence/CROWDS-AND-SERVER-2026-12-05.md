# Crowds and full worlds (2026-12-05)

Goals: [Cheap machines and full worlds](../ROADMAP.md#cheap-machines-and-full-worlds-goal-set-2026-12-05).
Builds on [graphics profiles](GRAPHICS-PROFILES-2026-12-04.md) (ADR-0044).

## Setup

- **Machine.** Same laptop as the graphics-profiles evidence: i7-13620H
  (16 threads), 31 GiB, Intel UHD (Raptor Lake-P, Mesa 26.1.6 ANV) and an
  RTX 4060 Laptop. Other work shared the host all night (load 7–10), and
  the Intel iGPU also drives the desktop compositor.
- **Server bench.** `cargo test --release -p tbg-world-server --lib
  capacity -- --ignored --nocapture`
  (`crates/tbg-world-server/src/runtime/session/capacity.rs`):
  - Four regions, 64 characters each, walking at random with new headings
    every 40 ticks, for 600 ticks after 40 warm-up ticks.
  - **Crowded:** every region's 64 characters on a 2 m spiral in one plaza.
  - **Spread:** a 16 m spiral; 158 characters find walkable spots.
  - Each tick enqueues movement, steps each region, projects every
    resident's view and encodes every changed snapshot. Encoding runs on
    the connection tasks in production; the bench times it separately.
- **Client captures.** The native performance lab (disposable PostgreSQL,
  dev server, private Sway display at 1920 × 1080, VSync off), automatic
  profile on the Intel iGPU (Low), 30 s per run. `--crowd 25` adds 25
  `tbg-world-loadtest` bots in the `concentrated` scenario around the
  player in Explorer City.
- **Noise.** The same client binary measured 53.3 and 58.1 FPS in two
  Explorer City runs on the iGPU. Client differences under about 8 % are
  not findings unless several interleaved rounds agree.

## Server: one projection pass per tick

Commits a33d9c5a (core) and daf82dd2 (server).

**Core.** `project_view` built two tree sets per recipient and looked up
every candidate. It now:
- reads each cell range's candidates (handle and position, in handle
  order) from a set built once per pass;
- applies the C006 enter/exit hysteresis in one merge walk against the
  previous membership;
- produces rows already sorted.

**Server.** A `ProjectionPass` also builds each visible entity's public
row once and copies it into every view that holds it. Only the
recipient-specific rider pose is filled per view.

| Crowded, 256 players (p50 / p99 ms) | HEAD | New core, old publish | Shared pass |
|---|---|---|---|
| World step | 0.69 / 1.44 | 0.69 / 0.90 | 0.65 / 1.17 |
| Projection | 4.61 / 10.89 | 2.79 / 3.57 | **1.45 / 2.80** |
| Owner thread (step + projection) | — | 3.36 / 4.37 | **2.11 / 3.84** |
| Encode (connection tasks) | 1.27 / 2.78 | 1.22 / 1.61 | 1.22 / 2.50 |
| Full tick | 6.45 / 15.61 | 4.59 / 5.94 | 3.36 / 6.23 |

Spread world, 158 players: projection p50 1.53 → 0.81 ms.

**Equality.** Snapshots stay 1,381 B on average (max 81 rows), 13.5 KiB/s per
client crowded and 5.1 KiB/s spread. The bench encodes every view twice, from
the pre-change publish and from the shared pass. The frames are identical:
77,056 crowded and 47,558 spread views. The C006 unit test keeps the former
tree-set algorithm and compares both new paths against it on 7,680 views each.

**Goal.** The owner tick p99 goal was ≤ 8.75 ms, a quarter of C024's 35 ms.
It is met: 3.84 ms for the owner thread, and 6.23 ms even with encoding
counted. One core now carries the full four-region world about nine times
over within C024. The process admission limit (128 connections) binds long
before the projection does.

## Client: crowds on the Intel iGPU

25 players around the camera (T1 = graphics-tiers client, automatic Low):

| Run | FPS | GPU ms | Main pass | Depth prepass | Shadows |
|---|---|---|---|---|---|
| Alone (explorer-city) | 57.0–58.8 | 14.4–16.6 | 10.3–11.6 | 0.46–0.53 | 1.0–1.2 |
| 25 players, round 1 | 38.4 | 22.7 | 14.3 | 3.04 | 2.53 |
| 25 players, round 2 | 36.6 | 23.4 | 14.6 | 3.04 | 2.41 |

Each remote player adds about six mesh instances: body, mount and gear.
They cost about 100 µs of depth prepass each, and more again in shadows
and the main pass. Human lod0 has 13,841 vertices with nine facial morph
targets; the raptor mount and gear add the rest.

### Rejected: skinned meshes out of the depth-only prepass (C3)

The prepass only buys early depth rejection, so a skinned mesh left out of
it renders the same pixels. The prepass fell from 3.0 to 0.27 ms, but the
main pass grew by about as much: the world behind each character was now
shaded and then covered.

| Run | Prepass | Main pass | GPU ms | FPS |
|---|---|---|---|---|
| T1, 25 players, round 1 / 2 | 3.02 / 2.98 | 14.46 / 14.23 | 22.54 / 22.84 | 38.1 / 35.8 |
| C3, 25 players, round 1 / 2 | 0.27 / 0.27 | 16.96 / 16.47 | 22.33 / 21.90 | 38.8 / 37.8 |
| T1 / C3 alone, river basin | 0.52 / 0.45 | 9.67 / 10.72 | 13.76 / 15.16 | 63.5 / 59.8 |

The patch was reverted.

The Intel main pass is bound by per-pixel shading, not by skinned vertices.
The earlier resolution sweep agrees: from 70 % to 60 % scale the opaque pass
fell 13.1 → 10.05 ms, in proportion to the pixels.

### Kept: no morph loop for a face at rest (C4, commit 841906b7)

The human lod0 carries nine facial morph targets on every vertex. The
vertex shaders skip each zero weight, but they still read all nine weights
for every vertex in the prepass, shadow and main passes. The vendored
`bevy_pbr` now reports no targets for an instance whose current and
previous weights are all exactly zero, such as a face between blinks.
Every vertex, normal, tangent and motion vector is unchanged by
construction. The WebGL2 uniform path is not touched.

Three interleaved rounds, 25 players, Intel, automatic Low:

| Build | FPS per round | Mean FPS | GPU ms (mean) | Prepass | Main pass | Shadows |
|---|---|---|---|---|---|---|
| T1 | 37.1 / 37.5 / 37.5 | 37.4 | 22.87 | 2.98 | 14.35 | 2.42 |
| C4 | 38.2 / 38.3 / 37.8 | 38.1 | 22.66 | 2.91 | 14.19 | 2.37 |

C4 led every paired round, but by only +0.7 FPS (2 %), which is within
single-run noise. This is a small, consistent gain, not a large one. Most
of a character's vertex cost is skinning, not the morph loop.

## Client: where the Intel main pass goes

A diagnostic client (never committed) hid one material category per run.
Intel iGPU, automatic Low, alone, 20 s per run. Main = main opaque pass,
in GPU ms.

| Hidden | Explorer City FPS | Main | Outer Forest FPS | Main |
|---|---|---|---|---|
| Nothing (two runs) | 58.5 / 60.0 | 10.39 / 10.07 | 63.6 / 62.8 | 9.23 / 9.43 |
| Terrain | 102.5 | 2.61 | 119.6 | 2.44 |
| Foliage | 64.1 | 9.78 | 73.7 | 8.56 |
| Other standard materials | 63.8 | 9.83 | 67.7 | 8.97 |
| Skinned meshes | 65.7 | 9.81 | 67.1 | 8.94 |
| Water | 58.9 | 10.41 | 63.8 | 9.19 |
| Nothing, terrain sampler at 2× anisotropy | 60.4 | 9.87 | 64.7 | 8.93 |

The terrain shader is about 7 of the 9–10 ms main pass in both regions.
Every other category costs well under 1 ms. The terrain covers most of
the screen, and each of its pixels blends up to four texture-array layers
with normals, roughness and procedural variation before lighting. Lowering
its anisotropic filtering from 8× to 2× saves only about 0.4 ms, so
texture filtering is not the main cost. That change would also blur
oblique ground, so it is not proposed.

### Inside the terrain shader

The terrain shader is an asset (`assets/shaders/terrain.wesl`), so variants
ran on the same client binary from a copied asset tree. Explorer City,
Intel, automatic Low, two 20 s rounds each:

| Variant (diagnostic only) | FPS | Main pass |
|---|---|---|
| As shipped | 62.5 / 63.3 | 10.03 / 10.02 |
| No lighting on the ground (base colour only, which also drops the normal-map reads) | 100.9 / 102.9 | 4.12 / 4.16 |
| No procedural noise (every noise field constant) | 70.2 / 69.8 | 8.35 / 8.52 |
| Layer mean colour constant instead of sampled | 66.2 / 66.3 | 9.26 / 9.23 |

Bevy's lighting of the ground pixels is the largest share. The ground's
own procedural noise is about 1.6 ms. Reading each layer's mean colour
from its 1×1 mip costs about 0.8 ms, though it is one constant per layer.

Mesa's compiler statistics (`INTEL_DEBUG=fs`) explain the rest. The
terrain fragment shader compiles only at SIMD8: 6,486 instructions, 219
sends, and 63 register spills with 189 fills to scratch memory. Bevy's
standard PBR fragment shader alone spills 68:210, so most of the pressure
comes from the shared lighting code, not from the ground.

**Kept: layer means from the uniform** (commit 8855e66c). The material
decodes each surface layer's 1×1 mip once on the CPU into the terrain
uniform. The shader drops to 6,277 instructions, 50:164 spills:fills and
215 sends. Same client binary, three interleaved rounds:

| Region | Before (FPS / main) | After (FPS / main) |
|---|---|---|
| Explorer City | 61.5 / 10.25 | **65.2 / 9.34** |
| Outer Forest | 66.0 / 9.35 | **69.2 / 8.58** |

It led every round in both regions. It is not bit-identical: the sampler
returned the texel at its own filtering precision, while the CPU decode is
exact. In stills on both GPUs (Explorer City and Outer Forest, High and
Low), 9–23 % of pixels move, almost all by one 8-bit level, and the mean
signed difference stays under 0.05 level per channel. Pixels that differ
by four levels or more cover 0.8–1.7 % of the frame, against 0.5–1.7 % for
a repeat of the same build. They sit on the animated rider, mount,
shadows and interface, not on the ground.

**Rejected:**
- *Branching around zero-weighted noise.* In layer interiors the boundary
  noise is multiplied by zero, so skipping it changes no pixel. It was
  slower: Explorer City 61.8 → 59.7 FPS, main pass 10.22 → 10.96 ms. The
  extra blocks cost more than the noise they skip.
- *Building the PBR input after the ground colour,* to shorten its live
  range. The Intel device was lost in every run.
- *A cheaper noise.* A texture or a different hash would change the
  ground's look, so it is not proposed.

## Goal check on the iGPU

The branch tip against the build before the two client changes (C4 = morph
skip only, with the former terrain shader). Intel, automatic profile (Low
on this machine), 30 s per run, two interleaved rounds:

| Scenario | Before (FPS per round) | Branch tip (FPS per round) | Main pass before → tip |
|---|---|---|---|
| Explorer City | 63.5 / 62.9 | **66.4 / 62.9** | 10.03 → 9.61 ms |
| Outer Forest | 67.2 / 68.0 | **69.9 / 70.3** | 9.16 → 8.58 ms |
| River Basin | 65.4 / 67.4 | **67.7 / 71.0** | 10.09 → 8.93 ms |
| Ancient Highlands | 68.0 / 68.8 | **68.7 / 72.6** | 9.72 → 9.06 ms |
| Explorer City, 25 players | 40.4 / 40.4 | **41.2 / 41.6** | 14.05 → 13.39 ms |

The host was quieter than earlier in the night, so the "before" builds also
ran faster here than in the tables above (the city alone 63.2 FPS here,
59.7 at 22:50). Compare within this table only.

- **Every region alone: met.** The branch tip ran at least 62.9 FPS in
  every run, and the four regions average 64.7, 70.1, 69.3 and 70.7 FPS.
  The baseline at the start of the round was 58.9, 65.9, 60.7 and 59.8 FPS.
- **25 players in Explorer City: not met.** 41.4 FPS, up from 37.4 at the
  start of the round. The crowd adds about 8 ms of GPU time: skinned
  vertices in the depth prepass (+2.5 ms), the shadow pass (+1.4 ms) and
  the main pass (+4.4 ms, vertices and character pixels). A crowd that
  cost nothing would still only reach the city's frame rate alone, about
  65 FPS now. Reaching 60 FPS with 25 players needs the skin cache (each vertex
  skinned once instead of three times) and a leaner lighting path, both
  proposed below, or visual choices that only the owner can make.

## Proposals that need the owner

None of these is enabled. Each is too large for this round, changes a
protocol API or the wire, or changes what a player sees, so each waits for
an owner decision.

- **A leaner lighting path for Low.** Lighting is the largest share of the
  ground's cost on the iGPU, and Bevy's standard PBR fragment shader
  spills 68:210 registers at SIMD8 there. Compiling out lighting features
  that a view is not using, such as the point and spot light loop in
  daylight, would need the pipelines specialized again when a light
  appears. That needs its own phase, with hitch measurements.

- **Skin once per frame (compute skin cache).** Unreal's GPU Skin Cache
  skins each vertex once in a compute pass. The depth, base and velocity
  passes then reuse the result. Here every skinned vertex is skinned three
  times on Low (prepass, shadow, main), so this is the lossless way to cut
  the crowd's vertex share. It is a large change to the vendored renderer,
  with new bindings and a vertex-pulling path. Estimate: days, not hours.
- **Encode snapshots by reference** (`tbg-world-protocol`). Every
  connection clones its whole `Snapshot` only to wrap it in `ServerMsg`
  before encoding. A borrowing encoder for the same bytes removes one
  allocation and copy per view per publish. The wire is unchanged, but the
  protocol crate's API changes.
- **Delta snapshots** (from the crowd-CPU front, in
  `docs/perf/SNAPSHOT-DELTA-PROPOSAL.md` on `perf/origins-crowd-cpu`):
  send only what changed since the client's last acknowledged snapshot,
  for about 60–70 % less egress. This changes the wire.
