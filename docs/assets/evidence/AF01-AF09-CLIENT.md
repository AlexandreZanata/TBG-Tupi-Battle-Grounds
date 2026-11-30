# AF01 and AF09 — Client registry and Asset Lab evidence

## Environment

Native Linux x86-64 under a virtual X display, Rust 1.99.0, Bevy 0.20.1,
Vulkan on a discrete NVIDIA GPU, debug build. Source: branch
`phase/af00-asset-contracts`. Windows and desktop web were not run.

The pinned `bevy_gltf` 0.20.1 source shows that its coordinate conversion
option defaults to off, so glTF axes reach the scene unchanged.

## Commands and results

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-client --test af01_registry_contract
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-core -p tbg-world-protocol
cargo fmt --all -- --check
```

The check finished with no warning. The registry contract reported
`5 passed`. The core and protocol packages reported 7, 7 and 9 passed.
Formatting passed. Clippy and a WASM check were not run.

The lab ran as
`tbg-world-client --asset-lab --asset <id> … --capture <png> --report <json>`.
The reports are in [`af09/`](af09/).

| Scenario | Observed |
| --- | --- |
| Orientation probe at `(0, 0)` cm, facing 0 | `probe_front (0, 0, 1)`, `probe_up (0, 2, 0)`, `probe_left (0.5, 0, 0)` |
| Orientation probe at `(300, 500)` cm, facing 2 | `probe_origin (3, 0, 5)`, `probe_front (4, 0, 5)`, `probe_up (3, 2, 5)`, `probe_left (3, 0, 4.5)` |
| Rig probe, `wave`, probe attached to `tip` | State `wave` playing, `socket_tip` and the attached `probe_origin` at the same position, 148 triangles observed against a 100 estimate for the subject alone |
| Rig probe, `idle`, 10 instances | 1,000 triangles observed and estimated, 40 joints, one cached model |
| Unregistered ID | `Fallback(UnknownAsset)`, the magenta placeholder |
| Registry with a defect | Registry rejected, `Fallback(RegistryUnavailable)` |
| New recipe built after the binary | `fixture_rig_probe_tall` loaded, played `wave` and resolved `socket_tip` with no Rust change or rebuild |
| `--instances 200` without the flag | Refused with exit code 2 |

Both poses match the table in ART-011, so the proposed mapping of
position and facing holds on this target.

![Orientation probe at 300, 500 cm facing 2](af09/orientation-300-500-facing2.png)

![Rig probe playing wave with skeleton, socket axes and an attached probe](af09/rig-wave-socket-attachment.png)

![Placeholder for an unregistered asset](af09/missing-asset-placeholder.png)

An agent inspected these captures. The first lab build washed out colors
through its tonemapper and light levels, hid the skeleton inside the mesh,
and reported a wrong entity count. Each was corrected and re-captured.

## Defect found by the shared vectors

The first client parser reported a duplicate asset key as an unknown field,
because it validated the first copy before seeing the second. The factory
reported it as malformed JSON. The client now checks duplicates first, and
both sides agree on all 21 vectors.

## Intermittent failure

One of roughly twenty lab runs ended with `NVVM compilation failed: 3`
from the graphics driver followed by a segmentation fault, after its
report was written and before its capture. The same arguments passed on
two reruns. The cause was not investigated. A capture run must be treated
as failed when its exit code is not 0.

## Limitations

- One target. No parity claim for Windows or desktop web.
- Frame rates near 30 per second come from a debug build on a virtual
  display and say nothing about performance.
- Only lod0 exists, so the LOD swap path never ran.
- Attachment does not call the equipment compatibility check yet.
- The lab has no rider mounting, wireframe, draw-call, memory, material or
  load-time readout, and its lighting is provisional.
- Runtime file hashing is not implemented.
