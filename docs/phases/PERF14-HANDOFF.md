# PERF14 handoff — GPU skin cache (stopped at SC00)

**For agents.** Read this before you touch skinning performance, a GPU skin
cache, or `third_party/bevy_pbr` skinned vertex paths. The owner-facing
record is the Portuguese [report](PERF14-REPORT.md); the design is the
[spec](PERF14-GPU-SKIN-CACHE.md).

| Item | Value |
| --- | --- |
| Branch | `perf/origins-gpu-skin-cache` (pushed; never merged) |
| Worktree | `/data/tbg-origins-skin-cache` |
| Base | `06f2ed97`, the entry merge of `origin/main` `36917d48` |
| Cargo target | `/data/tbg-origins-skin-cache-target` (seeded by copy) |
| Lab | `W=/data/tbg-gfx-perf-work` (outside git) |
| State | **Stopped at the SC00 payoff gate, 2026-12-05.** No code landed. |

## Do not repeat

The SC00 result is final for the Intel automatic Low profile at 25 players.
Do not rerun SC00, and do not restart SC01–SC08, unless the owner reopens
PERF14 in writing.

| Pass (GPU ms, mean of two ABBA rounds) | Base | Rest-pose probe | Recovered |
| --- | --- | --- | --- |
| Early depth prepass | 2.885 | 2.177 | 0.708 |
| Sun shadow | 2.857 | 2.404 | 0.454 |
| Main opaque | 12.643 | 12.669 | −0.026 |
| **Sum** | **18.385** | **17.250** | **1.135** |

The stop rule requires at least 2.0 ms. The cache would still pay a compute
dispatch, estimated at 0.5–1.0 ms, against the 1.2 ms net that the 5 %
keep rule needs.

Setup: Intel UHD, automatic profile (Low, scale 0.6, FXAA), Explorer City,
`--crowd 25`, 30 s per round, rounds base → diag → diag → base. The two
rounds on each side agree within 0.1 ms.

## What the numbers mean

- **The spec's estimate was wrong for the depth passes.** It expected the
  crowd's prepass cost to fall from +2.49 ms to +0.6–0.9 ms. With no
  skinning at all, the prepass still costs 2.18 ms. Without skinned meshes
  (C3), it costs 0.27 ms. Crowd geometry drives the depth passes: about
  1.4 M vertices and 0.9 M triangles per pass. A cache does not reduce that.
- **The probe took effect.** Vertex invocations were identical, at 1,386,497
  per pass. Clipped primitives moved from 921,801 to 923,607.
- **The main pass is confounded.** The rest pose (a T-pose) raised the
  main-pass fragment invocations by 9.5 %, from 1.065 M to 1.166 M. That
  hides any vertex saving there. The depth passes shade about 35 k
  fragments in both builds, so their 1.16 ms is a clean measurement.

## The only open question (needs the owner)

A corrected probe would settle the main pass. It needs two clients that both
draw the rest pose, so their fragment coverage is identical:

1. The existing `diag` client: rest pose, no skinning math.
2. A new client that runs the full joint blend and morph loop, then still
   emits the rest pose. Choose the output with a `select` on a runtime value
   the compiler cannot fold. The value must always pick the rest pose, for
   example a mesh-uniform field compared with an impossible constant.

The main-pass difference between them is the cost of the skinning math.
This takes one extra build and two crowd rounds, outside the approved scope.
Even if this probe recovers around 0.8 ms in the main pass, the net after the
compute dispatch stays near the 1.2 ms keep threshold. Do not run it without
owner authorization.

The spec notes that the High profile skins more often. The motion-vector
prepass skins twice, and point-light shadow faces skin again. A High or
NVIDIA target is a different question and would need its own approved
probe.

**Rejected by the owner; do not propose:**

- removing skinned meshes from the depth prepass (C3);
- CPU light clustering.

The roadmap's next lossless step is a leaner Low lighting path, in its own
phase ([perf roadmap](../perf/ROADMAP.md)).

## Draft code (never compiled)

The drafts for SC01–SC03, written while SC00 waited for the GPU lock, are in
[`docs/perf/drafts/PERF14-skin-cache-draft.patch`](../perf/drafts/PERF14-skin-cache-draft.patch).
It covers 20 files, +1723/−60. It applies cleanly to `06f2ed97` and
`516e6812`:

```bash
git apply --check docs/perf/drafts/PERF14-skin-cache-draft.patch
git apply docs/perf/drafts/PERF14-skin-cache-draft.patch
```

The same files are also in loose form in `$W/runs/skin/draft-sc01-sc03/`,
which has a README.

What it contains:

- **SC01.**
  - `render/skin_math.wesl`: the pure joint-blend, morph and transform
    functions.
  - `skinning.wesl` and `mesh_functions.wesl` now delegate to it.
  - The `SkinCacheSettings` and `SkinCacheSupport` decision in
    `MeshRenderPlugin::finish`.
  - The client's `TBG_SKIN_CACHE` switch
    (`crates/tbg-world-client/src/skin_cache_switch.rs`, wired into the
    desktop, game and launcher apps). `off` disables the cache.
- **SC02.**
  - `skin_cache_index` added to `MeshUniform` and `MeshInputUniform` (the
    latter replaces `pad1`, so the size is unchanged), mirrored in
    `mesh_types.wesl` and `mesh_preprocess.wesl`.
  - The `SKIN_CACHED = 1 << 6` instance flag.
  - `STORAGE` usage on the mesh slabs.
  - `render/skin_cache/{mod,settings,blocks,lifecycle,source}.rs`.
    `blocks.rs` has two unit tests.
- **SC03.**
  - `render/skin_cache/jobs.rs`, with the workgroup-coverage test.
  - `render/skin_cache/pass.rs`: two pipelines, bind groups per slab, and
    the once-per-frame dispatch with its `skin_cache` span.
  - The kernel, `render/skin_cache/skin_cache.wesl`.

Known gaps before it compiles:

1. `jobs` and `pass` are not declared in `skin_cache/mod.rs`, and their
   systems are not registered.
2. `jobs.rs` calls `RenderMeshInstances::mesh_instance_flags(entity)`. That
   accessor does not exist yet.
3. The lifecycle does not wait for the compute pipeline to be ready. The plan
   was a `can_cache` parameter on `blocks.update`.
4. All of SC04 is missing:
   - the `SKIN_CACHE` key bit (`1 << 25`) and the bindings 10/11;
   - vertex pulling in `mesh.wesl`, `prepass.wesl`, `io.wesl` and
     `forward_io.wesl`;
   - the material shader-override fallback;
   - capture of the motion key.

Deviations from the spec:

- The kernel lives at `render/skin_cache/skin_cache.wesl`, because
  `load_embedded_asset!` resolves the path relative to the module.
- The cache index is patched into the input uniform after collection. The
  mesh-uniform builder does not write it.

## SC00 diagnostic (kept out of git by rule)

`$W/runs/skin/sc00-diag.patch` is 1.5 KB. It touches only
`setup_morph_and_skinning_defs` in `third_party/bevy_pbr/src/render/mesh.rs`:

- it stops pushing the `SKINNED` and `MORPH_TARGETS` defs;
- it drops the joint attributes from the vertex fetch;
- it keeps the skinned bind group layouts.

Skinned meshes therefore draw the rest pose with the mesh transform. The spec
forbids committing it.

## Lab

- Scripts: `$W/runs/skin/tools/`.
  - `build.sh LABEL PACKAGE BIN`: one release package per call, under the
    build lock with two jobs, copied to `$W/bin/SK/LABEL`.
  - `run.sh`: a capture under the GPU lock via `$W/tools/tierrun.sh`.
  - `sc00.sh`: the ABBA driver. It skips completed rounds and exits 75 on a
    busy lock.
  - `glbstat.py`: skinned vertex, joint and morph counts.
- Binaries, all from `06f2ed97`: `$W/bin/SK/{server,loadtest,base,diag}`.
  Client SHA-256 prefixes: base `08d847c5`, diag `36d723d7`.
- Runs: `$W/runs/skin/sc00/{base,diag}-crowd-r{1,2}`, with the host-load and
  CPU logs. Summarize a run with `python3 $W/tools/tiersum.py <run>`.
- Asset counts: `$W/runs/skin/asset-dump.txt`.

| Asset | lod0 vertices | Joints | Morph targets |
| --- | --- | --- | --- |
| `human_base` | 13,841 | 53 | 9 (position only) |
| `identity_human` | 13,575 | 53 | 9 (position only) |
| `raptor_forest` | 7,301 | 28 | — |
| `arco_explorador` | 1,729 | 5 | — |

## Traps

- **GPU lock bursts.** Another front's Asset Lab QA holds
  `/tmp/tbg-gpu-capture-$(id -u).lock` in `flock -w 120` loops. Probe it with
  `flock -n -E 75 <lock> true`, do independent work between probes, and never
  wait in a loop.
- **The wire changes on merges.** Merging `origin/main` changed the protocol.
  Rebuild the server and the loadtest from the merged tree, as `bin/SK/*`
  does. The older `bin/Mserver` and `bin/Mloadtest` no longer match it.
- **ADR numbers.** ADR-0048 is already used twice. Check the next free number
  before you write a PERF14 ADR.
- **Host load.** Loads of 10–14 come from other fronts: an installed client
  on production with the NVIDIA GPU at 61–100 %, Blender, a VM and an
  emulator. FPS swings (35–38) do not decide anything; compare the per-pass
  GPU times. Never stop processes you did not start.
