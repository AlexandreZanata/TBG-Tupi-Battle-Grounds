# PERF14 — GPU skin cache: skin each vertex once per frame

**State: approved by the owner on 2026-12-05; stopped at the SC00 gate
the same day (1.14 ms recovered of the 2.0 ms required).** See the
[report](PERF14-REPORT.md) and the [agent handoff](PERF14-HANDOFF.md).
It follows up PR #157
(`perf/origins-graphics-tiers`) and its
[crowd evidence](../perf/evidence/CROWDS-AND-SERVER-2026-12-05.md#proposals-that-need-the-owner).

## Goal

The goal is at least 60 FPS on the Intel UHD (Raptor Lake-P), automatic Low,
in Explorer City with 25 other players
([Cheap machines and full worlds](../perf/ROADMAP.md#cheap-machines-and-full-worlds-goal-set-2026-12-05)).
Today that scene runs at 41.4 FPS.

Each skinned vertex is now skinned in every pass that draws it: the depth
prepass, the sun shadow pass and the main pass. PERF14 skins it once per
frame in a compute pass. Each pass then reads the pre-skinned world
position, normal and tangent, and the previous-frame position for motion
vectors. This is the model of Unreal's GPU Skin Cache.

The change must be lossless. Players see the same pixels, proven with
deterministic stills against the same-build floor (rule 4 of the perf
roadmap).

This phase alone is not expected to reach 60 FPS. The estimate below is 44–48
FPS. A leaner Low lighting path is the other half of the goal and is a separate
proposal.

## Read first

- [`AGENTS.md`](../../AGENTS.md): the Origins desktop milestone,
  non-negotiables 3 and 8, *Verification*.
- [`docs/VALIDATION.md`](../VALIDATION.md): the build lock and deferrals.
- [Crowd evidence](../perf/evidence/CROWDS-AND-SERVER-2026-12-05.md):
  "Client: crowds on the Intel iGPU", "Goal check on the iGPU", "Proposals
  that need the owner".
- [Perf roadmap](../perf/ROADMAP.md): "Cheap machines and full worlds" and
  its five rules.
- [`third_party/bevy_pbr/ORIGINS-PATCH.md`](../../third_party/bevy_pbr/ORIGINS-PATCH.md)
  for the patches this phase extends.
- In `third_party/bevy_pbr/src`:
  - `render/skin.rs`, `render/morph.rs`
  - `render/skinning.wesl`, `render/morph.wesl`
  - `render/mesh.wesl`, `render/mesh_types.wesl`, `render/mesh_functions.wesl`
  - `prepass/prepass.wesl`, `prepass/io.wesl`, `render/forward_io.wesl`
  - in `render/mesh.rs`: `setup_morph_and_skinning_defs`, `MeshUniform`,
    `MeshInputUniform` and `set_mesh_motion_vector_flags`
  - in `render/gpu_preprocess.rs`: `AuxiliaryPreprocessingLeader`
- Bevy 0.20 compute examples on disk
  (`~/.cargo/registry/src/index.crates.io-*/bevy-0.20.*/examples/shader/`),
  never older APIs from memory.

## Entry gate

- The owner approved this spec (2026-12-05).
- The base is this branch, `perf/origins-graphics-tiers` plus this spec. If
  PR #157 has merged by the time work starts, merge a fresh `origin/main` into
  this branch. Never rebase it.
- `/tmp/tbg-wlr` (the headless Sway the lab needs) exists. If it is gone,
  rebuilding it needs a package download. Ask the owner first.

## Where the time goes today

From the lab runs behind the evidence (`/data/tbg-gfx-perf-work/runs/c3/`,
build T1, Intel, automatic Low, Explorer City):

| Pass | Alone (ms) | 25 players (ms) | Crowd adds | Vertex shader invocations, alone → crowd |
|---|---|---|---|---|
| Early depth prepass | 0.53 | 3.02 | +2.49 | 193,047 → 1,386,497 |
| Sun shadow (one cascade on Low) | 1.16 | 2.33 | +1.17 | not reported |
| Main opaque | 11.55 | 14.46 | +2.91 | 193,047 → 1,386,497 |
| **Sum** | | | **+6.57** | |

One rider at lod0 has these meshes:

| Mesh | Vertices | Skinning |
|---|---|---|
| `human_base` | 13,841 (two primitives) | 53 joints, nine position-only face morph targets |
| `raptor_forest` | 7,301 (two primitives) | 28 joints |
| `arco_explorador` | 1,729 | 5 joints |
| Saddle and pack | 1,634 | Rigid (not skinned) |

That is about 22,900 skinned vertices per rider. For 26 riders (25 others
plus the local one), it is about 0.6 M skinned vertices.

The crowd adds about 1.2 M vertex shader invocations per pass. That is about
two per skinned vertex, because the post-transform cache reuses only about
half of them. If the shadow pass draws about as many (the lab does not
report its count), every frame on Low runs about 3.6 M skinning evaluations
for 0.6 M vertices. On High, the motion-vector prepass skins every vertex
twice (current and previous). Point-light shadow faces add more.

C3 showed that the skinned share of the depth prepass is about 2.7 ms
(3.0 → 0.27 ms without it). That pass shades almost no fragments (36 k
fragment invocations in the C4 crowd run), so this share is vertex work.

Mesa's Intel compiler runs vertex shaders at SIMD8, while a compute shader
can run at SIMD16 or SIMD32. SC03 records both with `INTEL_DEBUG=vs,cs`.

## Design

### Summary

1. **Compute dispatch.** One compute dispatch per frame for each vertex slab
   that holds skinned meshes. It runs before any pass that draws skinned
   meshes. For every skinned mesh instance visible in any view, it:
   - reads the rest vertex from the mesh's vertex slab;
   - applies the morph targets;
   - blends the joints;
   - writes the world position, normal and tangent, and the previous
     position when a view needs motion vectors, into a per-instance block
     of the skin cache.
2. **Vertex pulling.** The vertex shaders of the depth prepass, the shadow
   pass and the main pass, under a new `SKIN_CACHE` shader def, read those
   results by `vertex_index` instead of skinning. UVs and colours still come
   from the vertex buffer.
3. **What stays the same.** Draw calls, batching, index buffers, culling and
   materials do not change.
4. **Classic path.** The joint and morph buffers keep being uploaded and
   bound. Every pipeline without the `SKIN_CACHE` bit keeps working
   unchanged: wireframe, custom vertex shaders, WebGL2 and instances without
   a cache block.

### Data layout

**Skin cache data.** One `array<f32>` storage buffer, `SkinCache::data`. Each
cached instance owns one contiguous block, in structure-of-arrays order, so
the depth and shadow passes touch positions only:

| Stream | Floats per vertex | Contents | Read by |
|---|---|---|---|
| `positions` | 4 | World position as a `vec4`, including the skin blend's `w` | Every pass |
| `frames` | 7 | World normal (3) and world tangent (4, sign applied) | Main pass, and the normal prepass when one is active |
| `prev_positions` | 4 | Previous-frame position (see below) | Motion-vector prepass only |

Notes on the layout:

- **Full precision.** Every value is a full `f32`. Packing normals or
  tangents, or using half floats, would change pixels, so it is out of
  scope.
- **`w` is stored.** The skin matrix's last row is `(0, 0, 0, Σw)`, and
  `Σw` is not exactly 1.0 in `f32`. The motion-vector fragment code
  multiplies the full `vec4`, so `w` must survive the cache.
- **Allocation.** Blocks are allocated in units of 64 vertices with
  `offset_allocator`, already a `bevy_pbr` dependency used by `skin.rs`. The
  `positions` stream starts 16-byte aligned. The buffer grows by 1.5× like
  the joint buffer. Every stream is rewritten each frame, so a regrown
  buffer needs no copy.
- **`prev_positions` only when needed.** The stream is allocated only while
  some extracted view has a motion-vector prepass. When that changes, for
  example on a profile switch, every block is reallocated.
- **Size at 25 riders on lod0.** About 0.6 M × 44 B = **26 MB**, plus 9.5 MB
  when motion vectors are on.

**`SkinCacheDescriptor`.** One per cached instance, in a storage array whose
indices stay stable. This copies the morph descriptor pattern in `morph.rs`:

```wgsl
struct SkinCacheDescriptor {
    positions: u32,       // float index of vertex 0's position
    frames: u32,          // float index of vertex 0's normal + tangent
    prev_positions: u32,  // float index of vertex 0's previous position, or 0xffffffff
    vertex_count: u32,
};
```

**Descriptor index on the mesh.** The instance finds its descriptor through a
new `skin_cache_index: u32` (`u32::MAX` when not cached), stored without
resizing either mesh struct:

- `MeshInputUniform` uses the existing `pad1`.
- `MeshUniform` uses the 8-byte tail padding after `metadata_index`. The
  struct stays 176 bytes. This matters because WebGL2 derives
  `PER_OBJECT_BUFFER_BATCH_SIZE` from that size.
- `mesh_preprocess.wesl` copies the field like `morph_descriptor_index`.

The descriptor index is stable for as long as the entity keeps a skin. Its
block offsets may move every frame without touching the input uniform. This
solves the same problem `prepare_morph_descriptors` documents: input uniforms
are not rewritten unless the instance changes.

### Bindings

**Mesh bind group (group 2).** Only the skinned layouts change, and only on
platforms that support the cache:

- `skinned`
- `skinned_motion`
- `morphed_skinned`
- `morphed_skinned_motion`

| Binding | Resource | Stage | New |
|---|---|---|---|
| 0, 1, 6, 9 | Mesh, joints, previous joints, metadata | Vertex | No (kept) |
| 2, 3, 7, 8 | Morph weights, targets, previous weights, descriptors | Vertex | No (kept) |
| **10** | `skin_cache_descriptors: array<SkinCacheDescriptor>` | Vertex | Yes |
| **11** | `skin_cache: array<f32>` (read only) | Vertex | Yes |

These layouts are deliberately a superset of today's:

- The cached and classic pipelines of the same mesh share one layout and one
  bind group.
- `SetMeshBindGroup` needs no new case.
- An instance drawn by a pipeline without `SKIN_CACHE` (wireframe, a custom
  vertex shader) still finds its joint and morph bindings.

The vertex stage gains two storage bindings. At startup, the cache is
enabled only if
`limits.max_storage_buffers_per_shader_stage` covers the largest skinned
layout plus the view bindings.

**Skin cache compute pipeline (its own group 0).**

| Binding | Resource | Access |
|---|---|---|
| 0 | `jobs: array<SkinCacheJob>` | Read |
| 1 | `groups: array<vec2<u32>>`, one (job, first vertex) pair per 64-vertex workgroup | Read |
| 2 | `source: array<u32>`, one vertex slab as raw words | Read |
| 3, 4 | `joint_matrices`, `prev_joint_matrices` (`SkinUniforms` current and previous buffers) | Read |
| 5, 6 | `morph_weights`, `prev_morph_weights` | Read |
| 7 | `morph_targets: array<MorphAttributes>`, one morph slab | Read |
| 8 | `morph_descriptors` | Read |
| 9 | `skin_cache_descriptors` | Read |
| 10 | `skin_cache: array<f32>` | Read-write |

```wgsl
struct SkinCacheJob {
    source_first_word: u32,  // vertex 0 of this mesh in the slab, in 32-bit words
    stride_words: u32,       // vertex stride / 4 (72 B → 18 for these assets)
    position_word: u32,      // attribute offsets within one vertex, in words
    normal_word: u32,
    tangent_word: u32,
    joints_word: u32,        // Uint16x4: two words, unpacked with extractBits
    weights_word: u32,
    vertex_count: u32,
    joint_offset: u32,       // SkinUniforms index, the same value as current_skin_index
    morph_descriptor: u32,   // 0xffffffff when the mesh has no morph targets
    cache_descriptor: u32,
    flags: u32,              // HAS_PREVIOUS_SKIN, HAS_PREVIOUS_MORPH, SIGN_DETERMINANT_POSITIVE
};
```

**Reading vertex slabs.** The compute pass reads them as storage. The
render-world `MeshAllocatorSettings::extra_buffer_usages` gains `STORAGE`, a
public `bevy_render` setting, so `bevy_render` needs no patch. This happens
only when the cache is supported, and before `MeshAllocator` is created in
`MeshAllocatorPlugin::finish`.

If the plugin order makes that impossible from `bevy_pbr`, the fallback is to
set it from the client app at startup. Record the choice under *Deviations*.
WebGL2 never gets the usage.

**Grouping and limits.** Jobs are grouped by (vertex slab, morph slab). There
is one cached bind group per pair, and the pair is in practice one slab
each. A frame with more than 65,535 workgroups splits the dispatch over `y`.
25 riders need about 9,300.

### The compute pass

**Kernel.** `render/skin_cache.wesl`, workgroup size 64, one invocation per
vertex. For vertex `v` of job `j`:

1. Read `position`, `normal`, `tangent`, `joints` and `weights` from
   `source` with `bitcast<f32>` and `extractBits`. The inputs are exactly
   the bits the vertex fetch delivers today.
2. **Morph targets** (see the next section).
3. Blend the joints: `world_from_local = blend_joints(weights, M[o+i.x], …)`.
4. Write:
   - `positions = world_from_local * vec4(position, 1)`, the full `vec4`;
   - `normal = skin_normals(world_from_local, normal)`;
   - `tangent = tangent_local_to_world(world_from_local, tangent, sign)`,
     keeping today's zero-tangent branch.
5. When the pipeline variant has `PREVIOUS`, write `prev_positions` (see
   *Previous-frame positions*).

**Bit identity through shared functions.** Today's math moves, unchanged,
into pure WGSL functions that take matrices and vectors as arguments:

- `blend_joints` (the four-term sum in `skin_model`);
- `skin_normals`;
- `tangent_local_to_world`, which is `mesh_tangent_local_to_world` with the
  determinant sign as a parameter;
- `mesh_position_local_to_world`.

The classic vertex path and the compute kernel both call them, so both
compile the same expression trees in the same order. Rounding can still
differ if a driver fuses multiply-adds differently in the compute and vertex
stages. The stills decide that (see *Pixel proof*).

**Two specialized pipelines.** One variant has `PREVIOUS` and one does not.
They are compiled through `SpecializedComputePipelines` like the
preprocessing pipelines.

**Recording once per frame.** The dispatch must precede the first pass that
draws a skinned mesh:

- On High, point and spot light shadow views are root views that run their
  `Core3d` schedule before the cameras.
- The dispatch is recorded once per frame by the first `Core3d` run, in a new
  system `skin_cache_dispatch` ordered before `allocate_uniforms`.
- A per-frame leader resource is cleared in `RenderSystems::PrepareResources`.
  This is the same mechanism, and the same ordering assumption, as
  `AuxiliaryPreprocessingLeader`, which already relies on root views'
  command buffers preceding the cameras'.

**Measurement.** The pass records a `skin_cache` diagnostic time span. The
lab's `render_passes` then reports its GPU time next to the other passes,
and the measurement plan sums all of them.

**Job table.** A prepare system builds the jobs and the workgroup table from
the cached instances:

- it runs after `set_mesh_motion_vector_flags` and `prepare_morph_descriptors`;
- it walks instances in the order of their descriptor indices;
- the table is about 75 KB per frame at 25 riders, uploaded with the joints.

### Morph targets

**Order.** Morph deltas apply before skinning, in the same order as
`morph_vertex`:

- for `i` in `0..weight_count`, skip a zero weight;
- otherwise `p += w * d.position`, `n += w * d.normal`,
  `t.xyz += w * d.tangent`;
- read `weight_count` and the offsets from `morph_descriptors[job.morph_descriptor]`.

**What carries over:**

- **The face-at-rest skip (C4, 841906b7)** still applies. An instance whose
  current and previous weights are all zero has `weight_count == 0`, and its
  loop ends before its first read.
- **The human's targets** carry position deltas only. Their normal and
  tangent deltas are zero, but they are still read and added exactly as
  today, so the result does not depend on the asset.
- **The previous position** uses
  `prev_morph_weights[prev_weights_offset + i]` under the same loop bound,
  the same as `morph_prev_vertex`, and only when `HAS_PREVIOUS_MORPH` is
  set. Otherwise the rest position is used, as today.

**Out of scope.** Instances that are morphed but not skinned keep today's
path. Every Origins morph target is on a skinned human.

### Vertex pulling in the three passes

**The pipeline key.**

- `MeshPipelineKey::SKIN_CACHE = 1 << 25`. Update `LAST_FLAG`; the existing
  `const_assert`s check the bit budget.
- `RenderMeshInstanceFlags` gains `SKIN_CACHED`. It is set when the instance
  received a descriptor index this frame.
- The key bit comes from that flag where `HAS_PREVIOUS_SKIN` is set today:
  - `material.rs` (main pass);
  - `prepass/mod.rs` (prepass);
  - `render/light.rs` `specialize_shadows` (every shadow view).
- A material that overrides `vertex_shader` (main pass) or
  `prepass_vertex_shader` (prepass and shadows) never gets the bit for that
  pass. It falls back to the classic path. No Origins skinned material
  overrides either shader.

**Shader defs and vertex attributes.** Under `SKIN_CACHE`,
`setup_morph_and_skinning_defs` pushes the `SKIN_CACHE` def. Then:

- `io.wesl` and `forward_io.wesl` stop declaring position, normal, tangent,
  joint index and joint weight;
- the specialized vertex layout omits them, so the vertex fetch reads only
  the UVs (and colours);
- `@builtin(vertex_index)` is declared under `SKIN_CACHE` as well as
  `MORPH_TARGETS`.

**`mesh.wesl` (main pass).** With
`d = skin_cache_descriptors[mesh[i].skin_cache_index]` and
`v = vertex_index - mesh[i].first_vertex_index`:

- `out.world_position` = `positions[v]` (the full `vec4`);
- `out.position = position_world_to_clip(out.world_position.xyz)`;
- `world_normal` and `world_tangent` come from `frames[v]`.

UVs, colours, the instance index and the visibility-range dither are
unchanged. The dither still reads the mesh transform.

**`prepass.wesl` (depth prepass and every shadow view).**

- `world_position` and `position` come from `positions[v]`.
- The unclipped-depth emulation is unchanged.
- The normal prepass, when active, reads `frames[v]`.
- The motion-vector prepass reads `prev_positions[v]` (below).

### Previous-frame positions (motion vectors)

Low has no motion-vector prepass, so it never pays for this stream. High and
Extra-High use TAA with a motion-vector prepass.

**Recomputed, not reused.** The cache recomputes the previous position from
the previous joints and morph weights. It does not reuse last frame's
`positions` (the ping-pong scheme). This keeps today's semantics in every
edge case, including:

- the first frame of a skin;
- a skin allocation that moved;
- the joint buffer regrowth that `prepare_skins` notes as a known one-frame
  motion error.

**Per instance, using the same flags as today's shader defs:**

- **`HAS_PREVIOUS_SKIN` set.** `prev_positions[v]` holds
  `blend_joints(weights, prevM…) * vec4(prev_morphed_position, 1)`, the
  final previous world position.
- **`HAS_PREVIOUS_SKIN` clear.** `prev_positions[v]` holds
  `vec4(prev_morphed_position, 1)` in local space. The prepass vertex shader,
  which carries the same `HAS_PREVIOUS_SKIN` def in its key, multiplies it by
  `get_previous_world_from_local(instance)` exactly as today's `@elif(SKINNED)`
  branch does.

The job flags and the pipeline key both come from `RenderMeshInstanceFlags`
in the same frame, after `set_mesh_motion_vector_flags`.

**Later optimization, out of scope here.** Ping-pong reuse would halve the
High-profile compute work. It changes motion vectors on edge frames, so it
would need its own proof and owner decision.

### Eligibility and fallback

**The cache is supported** on a device only when all of these hold:

- storage buffers are supported (`!skins_use_uniform_buffers(limits)`);
- `DownlevelFlags::COMPUTE_SHADERS` is present;
- the storage-buffer limit check above passes;
- `SkinCacheSettings::enabled` is true.

**A skinned instance is cached** only when its mesh layout has exactly:

- `Float32x3` positions and normals;
- `Float32x4` tangents;
- `Uint16x4` joint indices;
- `Float32x4` joint weights;
- no `MeshAttributeCompressionFlags`.

Every other instance keeps the classic path through the same bind group.

**`SkinCacheSettings { enabled }`** is a render-world resource:

- the client sets it at startup from the environment variable
  `TBG_SKIN_CACHE` (`off` disables it; the default is on);
- it is a diagnostic switch and an escape hatch for a driver bug, not a
  graphics setting;
- it makes same-binary A/B possible, which removes build noise from both
  the stills and the frame-rate rounds.

### Lifecycle

**Descriptors.** A new `prepare_skin_cache_descriptors` system mirrors
`prepare_morph_descriptors`. It runs in `RenderSystems::PrepareMeshes`,
before `collect_meshes_for_gpu_building`, which then writes the index into
`MeshInputUniform`.

- It assigns a descriptor index to every skin that `extract_skins` keeps,
  if its mesh is eligible.
- An entity keeps its index while it keeps its skin.
- When the skin goes, the index goes to a free list, as
  `gpu_descriptor_free_list` does for morphs.
- `SKIN_CACHED` is set only when the instance has both a descriptor and a
  block this frame. An instance whose block could not be allocated falls
  back to the classic path.

**Blocks.** A block is sized from `RenderMesh::vertex_count`. It is
allocated in the prepare system and reallocated when any of these changes:

- the instance's mesh asset (LOD swap, or the first-person body mask
  swapping `Mesh3d`);
- its vertex count;
- the `prev_positions` requirement.

**Mesh not prepared yet.** Such an instance is not drawn this frame, as
today, so it needs no block.

**Coverage.** The cache skins every instance with a skin allocation, which
means instances visible in at least one view, the same set `extract_skins`
keeps. An instance culled on the GPU for one view but drawn in another
(shadows) is skinned once and reused, which is the point. An instance culled
in all views on the GPU is skinned anyway. That cost is accepted and
measured.

### WebGL2

**The current path stays.** On WebGL2 the cache is never supported, because
there are no storage buffers and no compute. So:

- `extra_buffer_usages` keeps no `STORAGE`;
- the skinned layout descriptors are the same as today, field for field;
- no compute pipeline is queued;
- the `SKIN_CACHE` key bit is never set, so every `@if(SKIN_CACHE)` block is
  stripped and the shaders the browser compiles are today's;
- `MeshUniform` stays 176 bytes, so the uniform batch size is unchanged. A
  unit test asserts this.

**Compilation.** The new Rust code contains no `cfg(target_arch)`. The
support check is a runtime decision, so every type and system compiles for
`wasm32` and is never used there.

The 2026-12-03 desktop milestone defers WASM builds. The
`cargo check --target wasm32-unknown-unknown -p tbg-world-client --lib`
check is queued for the web phase, or runs once at consolidation only if the
owner explicitly allows it. Until then it is recorded as **pending**, never
claimed.

**Same look.** Web renders with the classic path, which is the control the
native cache path is proven identical against. A browser capture stays
pending until the web phase.

## Work order

Commit after each step. Each step runs the minimal checks under
*Validation*.

### SC00 — Payoff probe (diagnostic, never committed)

This probe checks, before days of work, that cheap skinned vertex shaders
would recover enough time:

1. Build a diagnostic client whose skinned vertex shaders skip the joint
   blend and morph loop. They draw the rest pose with the mesh transform,
   reading only the position and UVs: the cheapest vertex shader a cache
   can give.
2. Run two interleaved crowd rounds against the base client with the
   measurement setup below.
3. Record the prepass, shadow and main pass times.

The pixels are wrong (T-pose), so the run only measures cost.

**Stop rule.** If the three passes together recover less than 2.0 ms at 25
players, stop the phase and report. The 5 % keep threshold below needs
about 1.2 ms net (5 % of 24.2 ms). The compute pass is estimated at
0.5–1.0 ms, and the probe is a ceiling: a real cached shader also reads a
storage buffer. So a smaller recovery cannot pass reliably.

### SC01 — Shared math and the switch (no behaviour change)

- Factor the pure functions listed under *The compute pass* out of
  `skinning.wesl` and `mesh_functions.wesl`. Make today's vertex paths call
  them.
- Add `SkinCacheSettings`, the support check and the client's
  `TBG_SKIN_CACHE` reading.
- **Proof:** stills of the base build and of this build with the cache
  `off` show no differing pixel inside the deterministic mask (*Pixel
  proof*, set A).

### SC02 — Storage, descriptors and allocation

- Add the `STORAGE` slab usage.
- Add the `SkinCache` resource (data and descriptor buffers, the allocator,
  the descriptor free list).
- Add `skin_cache_index` in the two mesh structs and `mesh_preprocess.wesl`.
- Add the `SKIN_CACHED` instance flag.
- Add the lifecycle above.

**Tests**, queued for consolidation, not run on the front:

- `MeshUniform` and `MeshInputUniform` keep their current `min_size()`.
- A descriptor index survives a block reallocation.
- Removing a skin frees its index and its block.

### SC03 — Compute pass

- Add `skin_cache.wesl`, the two pipelines, the job and workgroup tables,
  the per-slab bind groups, the once-per-frame dispatch and the
  `skin_cache` span.
- **Test (queued):** the workgroup table covers every vertex of every job
  exactly once and never crosses a job.
- **Compute-cost gate.** Nothing reads the cache yet, so measure the
  dispatch alone in two crowd rounds:
  - the `skin_cache` GPU time at 25 players;
  - `INTEL_DEBUG=cs` for the SIMD width and spills.
- If the SC00 recovery minus this dispatch cost is under 1.2 ms on Intel
  Low, stop and report: the phase cannot pass the keep threshold.

### SC04 — Vertex pulling

- Add the `SKIN_CACHE` key bit and def, and the queue changes in the three
  specializers.
- Add bindings 10 and 11 to the skinned layouts, the shader changes in
  `mesh.wesl`, `prepass.wesl`, `io.wesl` and `forward_io.wesl`, and the
  trimmed vertex layouts.
- Add the material shader-override fallback.

### SC05 — Edge cases

- **Smoke run.** On Linux, the crowd run plus a manual session: mount and
  dismount, first person on and off, a runtime profile switch Low ↔ High
  (`prev_positions` reallocation), bots joining and leaving, and the LOD
  swap in the Asset Lab.
- **Pass condition.** No wgpu validation error in any `client.log`.
- **Look sign-off** stays with the owner.

### SC06 — Pixel proof

Run the procedure below on Intel and NVIDIA. Every set must pass before
SC07.

### SC07 — Measurement

Run the plan below. Keep or revert by its rule. A revert is recorded in the
evidence with its numbers, as C3 was.

### SC08 — Documents and report

- `third_party/bevy_pbr/ORIGINS-PATCH.md`: a skin cache paragraph and the
  upgrade note.
- An ADR under `docs/decisions/` with the next free number.
- A section and matrix row in
  [`docs/ui/DESKTOP-UI-CONTRACT.md`](../ui/DESKTOP-UI-CONTRACT.md) with the
  cases below. Windows and web stay pending until checked.
- Evidence at `docs/perf/evidence/SKIN-CACHE-<date>.md`.
- Roadmap rule 3 rewritten: each skinned vertex is skinned once per frame,
  and each pass reads the cache.
- The phase report `docs/phases/PERF14-REPORT.md`.

## Pixel proof

The test is deterministic stills against the same-build floor. A capture
that differs from its control only where the same build differs from itself
is not a finding.

`pixdiff3.py BASE_A BASE_B CANDIDATE`
(`/data/tbg-gfx-perf-work/tools/`) masks the pixels that differ between two
runs of the control and compares the candidate inside and outside that mask.

### Builds and modes

| Label | Build | Mode |
|---|---|---|
| P0 | Phase base (`1399c138` client) | — |
| OFF | Phase tip | `TBG_SKIN_CACHE=off` |
| ON | Phase tip | default |

### Set A: in-world stills, no crowd

**What it covers.** The lab's `--still`
(`crates/tbg-world-client/src/game/still.rs`) freezes virtual time, seeks
every animation player to 0.5 s and resets TAA. The local rider and mount
are in frame.

**Matrix:**

- Explorer City 10:00 and Outer Forest 11:00;
- High (TAA, motion vectors) and Low (FXAA, depth prepass);
- Intel and NVIDIA.

**Captures per cell:** P0 twice (the floor), OFF, ON.

**Pass:**

- **Inside the deterministic mask:** zero differing pixels for OFF against
  P0. ON against P0 is expected to show zero as well; any exception must
  meet the set B rule 4 fallback.
- **Outside it:** within the floor, in both count and maximum. The floor is
  P0's second run against its first.

### Set B: character stills in the Asset Lab, frozen pose

Set A cannot prove skinned pixels by itself. The same-build floor partly
covers the animated rider and mount (see the C4 and terrain-mean entries
in the contract).

**Lab change (diagnostic only).** Add the Asset Lab capture option
`--freeze SECONDS`, reusing the freeze from `game/still.rs`:

- pin virtual time and seek every clip;
- the blink morph follows virtual time, so it freezes too;
- then capture after the same settle frames.

Check first whether the lab's existing Pose Lab options already freeze the
body clip and the blink. Add the option only if they do not.

**Subjects:**

- `human_base` lod0 frozen mid-blink (nonzero face weights);
- `human_base` lod0 frozen at rest (zero weights, the C4 path);
- `human_base` lod1;
- a rider on `raptor_forest` with `arco_explorador` attached;
- 25 `human_base` instances at 2.5 m spacing.

**Matrix:** each subject in Low and High, on Intel and NVIDIA. Captures per
cell: OFF twice (the floor), ON.

**Expected:** byte-identical.

**Rule 4 fallback.** If a driver contracts multiply-adds differently in the
compute stage, the step still passes only if every differing pixel:

- sits on a skinned surface or its shadow;
- differs by one or two 8-bit levels;
- shows no bias in any channel.

The evidence and the contract entry then say "same math, rounding only",
with the measured spread. Anything larger fails the step.

### Set C: motion vectors under TAA

Frozen stills have zero motion. To prove nonzero motion vectors:

- the same Asset Lab subjects run the `run` clip under
  `TimeUpdateStrategy::ManualDuration(1/60 s)`, so every frame advances by
  exactly one step;
- TAA is on (High);
- capture after 128 frames.

TAA history then depends on every frame's motion vectors, deterministically.
Compare as in set B.

### Windows

The same set B comparison of OFF and ON, on the Windows rig (DX12), runs at
consolidation. It is recorded as pending until then (non-negotiable 8).

## Measurement plan

**Builds.** One release client from the phase tip, built under the validation
lock (below). Two wrappers make the same binary run both ways:

- `bin/SC/on.sh`: `exec …/tbg-world-client "$@"`;
- `bin/SC/off.sh`: `exec env TBG_SKIN_CACHE=off …/tbg-world-client "$@"`.

The earlier rounds passed shell-script clients to `tierrun.sh` the same way
(`tiers/d1attr.sh`). The server and the load test are the existing
`bin/Mserver` and `bin/Mloadtest`, because the wire does not change.

**The capture command.** Every capture holds the shared GPU capture lock.
A busy lock (exit 75) skips that capture. The script skips captures that
already have a `profile.json`, so rerun it later. Never wait or poll.

```bash
W=/data/tbg-gfx-perf-work
flock -n -E 75 "/tmp/tbg-gpu-capture-$(id -u).lock" \
  "$W/tools/tierrun.sh" "$W/runs/skin/on-crowd-r1" "$W/bin/SC/on.sh" explorer-city \
  --legacy --repeat 1 --revision <phase-tip> --preset Auto --adapter Intel --duration 30 \
  --crowd 25 --loadtest "$W/bin/Mloadtest" > "$W/runs/skin/on-crowd-r1.log" 2>&1
```

### Rounds

All Intel rounds use the automatic profile, which selects Low on this
machine, 30 s each, in ABBA order against drift.

| Set | Scenario | Rounds | Order |
|---|---|---|---|
| Crowd | Explorer City, `--crowd 25` | 4 | ON OFF · OFF ON · ON OFF · OFF ON |
| Alone | Explorer City, then Outer Forest | 2 each | ON OFF · OFF ON |
| NVIDIA (reported, not judged; the 4060 was power-capped) | Explorer City alone and with `--crowd 25`, `--preset High`, no `--adapter` (the default adapter is the RTX 4060, as in `tiers/c4stills.sh`) | 2 each | ON OFF · OFF ON |

**Recorded per run:**

- FPS and GPU ms;
- `early prepass`, `per_view_shadow_pass`, `main_opaque_pass_3d` and
  `skin_cache` GPU ms;
- vertex-shader invocations per pass;
- host load (`hoststate.sh`, `cpulog.py`).

`INTEL_DEBUG=vs,cs` shader statistics are recorded once per build, through
`bin/fsdump/client.sh`. They show the trimmed vertex shaders and the compute
kernel's SIMD width and spills.

### Keep rule

All three conditions must hold:

1. **Crowd.** ON leads every paired crowd round, the mean FPS gain is at
   least 5 %, and in every round the sum of `skin_cache`, prepass, shadow
   and main GPU ms is lower with ON.
2. **Alone.** No alone round has ON more than 3 % below its pair, and the
   alone means are within noise.
3. **Pixels.** Sets A–C passed.

Otherwise revert to the classic path. Do not just leave the switch off.
Record the result.

## Cost estimate

### Expected frame time on Intel automatic Low, 25 players

The main uncertainty is how much a cached vertex invocation costs: one
16-byte fetch and one matrix-vector product. Today's skinned invocation
fetches four joint matrices (256 B), blends them, runs the morph loop, then
transforms. SC00 measures that ceiling before the expensive steps.

| Pass | Crowd adds today | With the cache (estimate) |
|---|---|---|
| Early depth prepass | +2.49 ms | +0.6–0.9 ms |
| Sun shadow | +1.17 ms | +0.3–0.5 ms |
| Main opaque | +2.91 ms (vertex and character pixels) | +1.6–2.2 ms (the pixels stay) |
| Skin cache compute (0.6 M vertices once; 72 B read and 44 B written per vertex) | — | +0.5–1.0 ms |
| **Total** | **+6.57 ms** | **+3.0–4.6 ms** |

That is a saving of about 2.0–3.6 ms per frame. From 41.4 FPS (24.2 ms) it
gives about **44–48 FPS, +6 to +15 %**. On High, the saving per character
is larger: the motion-vector prepass skins twice today, and point-light
shadow faces skin again.

### Runtime cost

| Item | Cost |
|---|---|
| GPU memory | About 26 MB at 25 lod0 riders, plus 9.5 MB with motion vectors |
| GPU work | One compute dispatch per skinned vertex slab per frame |
| Uploads | About 75 KB per frame of job and workgroup tables |
| CPU | Well under 0.1 ms to build the tables |
| Bind group | Two more vertex-stage storage bindings in skinned layouts |

### Engineering cost (one strong executor)

The renderer internals are subtle, so a strong model is recommended as
executor.

| Step | Days |
|---|---|
| SC00 probe | 0.5 |
| SC01 shared math and switch | 0.5 |
| SC02 storage, descriptors, allocation | 1.5 |
| SC03 compute pass | 1.5 |
| SC04 vertex pulling | 1.5 |
| SC05 edge cases | 1 |
| SC06 stills (including the Asset Lab freeze) | 1 |
| SC07 measurement and SC08 documents | 1 |
| **Total** | **8.5**, about two calendar weeks with GPU-lock sharing |

**GPU lock time.** About 5 hours of captures in total:

- about 32 frame-rate runs of 2–3 minutes each, including the SC00 and SC03
  gates and the NVIDIA rounds;
- about 32 in-world stills (set A);
- about 90 Asset Lab stills (sets B and C).

**Exit points.** SC00 (after about half a day) and SC03 (after about four
days) can stop the phase early.

**Money.** None. There is no new dependency (`offset_allocator` and
`bytemuck` are already `bevy_pbr` dependencies), no paid service and no
asset change.

**Maintenance.** This is the largest vendored `bevy_pbr` patch so far. It
must be reapplied on every Bevy upgrade. Drop it if a pinned Bevy release
ships an equivalent cache.

## Risks

| Risk | Mitigation |
|---|---|
| Rounding differs between the compute and vertex stages (multiply-add fusion) | Shared pure functions; rule 4 fallback in set B |
| Writing 26 MB per frame costs more than expected on shared iGPU memory | SC03 compute-cost gate; the keep rule counts the compute time |
| `STORAGE` on every vertex slab slows the driver | Alone rounds must not regress |
| A new pipeline variant per skinned material stalls the first frame a character appears | Eligible instances only ever use the cached variant, so the variant count stays the same; watch for first-appearance hitches in SC05 |
| The leader-ordering assumption breaks with several cameras | Same assumption as the shipped auxiliary-preprocessing patch; SC05 includes the launcher preview |
| Vertex-stage storage-binding limit | Checked at startup; the cache is disabled if the limit is short |
| The shared Cargo target reuses stale crates | Use a per-worktree `CARGO_TARGET_DIR`, seeded by copy |

## Out of scope

- **Rejected, not to be proposed again:**
  - removing skinned meshes from the depth prepass (C3);
  - CPU light clustering.
- **Any visual change:**
  - packed or half-float cache streams;
  - skinning distant riders at a lower rate;
  - fewer joints per vertex.
- **Ping-pong previous positions** (see above).
- **Morph-only meshes; a cache on WebGL2; async compute.**
- **The leaner Low lighting path:** a separate proposal.
- **Server, protocol and assets.** Nothing outside `third_party/bevy_pbr`
  and the client's startup switch changes. The Asset Lab gets the
  diagnostic freeze option.

## Validation

Validation follows `docs/VALIDATION.md` and AGENTS *Verification*. The
owner's approval of this phase covers the following, and nothing broader
(no workspace check, clippy or test runs):

- the listed builds: the diagnostic SC00 client and one release client per
  measured tip;
- the captures listed above.

**Per step, on the front:**

- Format only the touched Rust files.
- Run the narrow checks under the build lock, with a per-worktree target
  directory (the shared-target hazard):

  ```bash
  flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
    env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-skin-cache-target \
    cargo check -p bevy_pbr --lib
  ```

  Then do the same with `-p tbg-world-client --lib`, as a separate call. A
  busy lock is a deferral, not a wait.

**Queued for consolidation:** `cargo test -p bevy_pbr --lib skin_cache`
(the SC02 and SC03 tests).

**Deferred and pending until done:**

| Check | Waits for |
|---|---|
| Windows set B | The Windows rig at consolidation |
| `wasm32` `cargo check` and a browser capture | The web phase (desktop milestone), unless the owner allows the check earlier |
| Owner sign-off on look | The owner |

## Report

`docs/phases/PERF14-REPORT.md` holds:

- the validation level;
- the SC00 and SC03 gate numbers;
- every set A–C diff summary, with mask sizes and floors;
- the measurement table per round, with means;
- the keep or revert decision;
- `INTEL_DEBUG` statistics;
- the commands actually run;
- deferred checks with reasons;
- *Deviations*.
