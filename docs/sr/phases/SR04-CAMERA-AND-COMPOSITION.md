# SR04 — Camera and composition

**State** — Implemented on Linux; Windows and web correspondence pending.

## Dependencies

Raptor Prototype 01 camera.

## Owning module

Client prototype (`crates/tbg-world-client/src/prototype/camera.rs`), C022-I05. SR phases refine these owners; they do not duplicate them.

## Objective

An elevated third-person camera with smooth follow, controlled orbit, limited zoom, occlusion handling and bounded draw distance.

## Affected files

`prototype/camera.rs`, `prototype/controls.rs`, `prototype/hud.rs`, `docs/ui/DESKTOP-UI-CONTRACT.md`.

## Work order

1. Keep presets A/B/C; revise them to 38°/10.5 m, 55°/17 m and 28°/7 m.
2. Ease focus, yaw, pitch and zoom with exponential rates (frame-rate independent); lead 1.1 m along the heading at walking speed.
3. Orbit with Q/E or a right-button drag; pitch clamped to 24–64°; zoom 6–20 m.
4. Cut in at once when trunks, canopies, rocks or ground block the view; ease back out at 2.5/s.
5. Far plane 150 m with linear haze from 38 to 125 m; no post-processing.
6. Map movement keys relative to the camera, snapped to the eight core facings.

## Tests and scoped verification

`cargo test -p tbg-world-client --lib prototype::camera` and `prototype::controls` (queued); Linux captures at the three presets. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Same framing at any frame rate; no view through occluders; the camera never shows entities the scene does not hold.

## Evidence

Camera captures in the SR00–SR05 evidence; Windows and web pending.
