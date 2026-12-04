# Bevy PBR 0.20.1

Source: the published crates.io package `bevy_pbr` 0.20.1, SHA-256 `1138d6ed9bbcc43a4d83878062869c20d4292f1112b177acfc1a20cf6ae14f3e`. The source, normalized package manifest, README and both upstream licenses are retained.

Origins changes group 0, binding 14 in `src/render/mesh_view_bindings.rs` and `src/prepass/mod.rs`. The fixed WebGL uniform contains 64 four-component vectors (1024 bytes). Storage-backed renderers use the minimum for one vector (16 bytes). This preserves the original shaders, LOD distances, dither transitions and batching in the main and shadow passes.

Origins also batches the early GPU preprocessing of point and spot light shadow views in `src/render/gpu_preprocess.rs`. Upstream, each such view is a root view of its own and records uniform allocation, bin unpacking and mesh preprocessing in passes and command buffers of its own: six times per point light. The first of these views to run in a frame now records the three stages for all of them, and the others record none. They all run before the cameras, every stage writes per-view buffers, and each view's stages still precede its shadow pass, so the GPU work is unchanged. Indirect parameters are still built per view, right before each shadow pass, because that build resets every batch set of the phase.

Remove the workspace patch and this directory when the next pinned Bevy release supplies the matching layout and either batches these stages or measures them as cheap. Until then, reapply both changes when upgrading. Verify a scene with dithered LOD meshes in WebGL when upgrading.
