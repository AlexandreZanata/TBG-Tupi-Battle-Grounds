# wgpu-core 30.0.2

Source: the published crates.io package `wgpu-core` 30.0.2, SHA-256 `ad661da2ee99f208c30090b585284b2ab5b8bf2358ddf2d2215592808ec62f1a`. The source, normalized package manifest, build script and both upstream licenses are retained; `Cargo.lock` and the packaging metadata files are dropped.

Origins changes `src/command/pass.rs` and the two `PassState` constructors in `src/command/compute.rs` and `src/command/render.rs`. Within one pass, each bind group's memory-init actions are registered once, and a render pass merges each bind group's usages into its scope once. Upstream repeats both on every rebind: the binder re-flushes every group above a changed index, and a Bevy bindless material group holds hundreds of textures, so command-buffer finish spent most of its time re-checking unchanged textures. The hal commands recorded are unchanged.

Remove the workspace patch and this directory when the pinned wgpu release registers bind-group actions once per pass. To verify, profile `CommandEncoder::finish` and compare deterministic stills (`scripts/origins-performance-lab.py run --still`).
