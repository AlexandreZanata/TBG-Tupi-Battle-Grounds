# Bevy PBR 0.20.1

Source: the published crates.io package `bevy_pbr` 0.20.1, SHA-256 `1138d6ed9bbcc43a4d83878062869c20d4292f1112b177acfc1a20cf6ae14f3e`. The source, normalized package manifest, README and both upstream licenses are retained.

Origins changes group 0, binding 14 in `src/render/mesh_view_bindings.rs` and `src/prepass/mod.rs`. The fixed WebGL uniform contains 64 four-component vectors (1024 bytes). Storage-backed renderers use the minimum for one vector (16 bytes). This preserves the original shaders, LOD distances, dither transitions and batching in the main and shadow passes.

Remove the workspace patch and this directory when the next pinned Bevy release supplies the matching layout. Verify a scene with dithered LOD meshes in WebGL when upgrading.
