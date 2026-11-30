# Origins desktop visual correspondence

Linux is the reference for the shared Origins gameplay viewport. Windows
and desktop web use the same scene, input, motion and HUD code. Record
functional and visual results separately per target. See
[C022](../contracts/C022-rendering-and-presentation.md).

| Case | Shared presentation | Reference evidence |
| --- | --- | --- |
| Connection and recovery | HUD shows connecting, region readiness, connection loss and reconnect action. Unknown transport errors use bounded text. | Linux connected HUD and recovery captured. Windows and web pending. |
| Region and camera | Catalog terrain and static obstacles in centimeters converted to meters. Elevated camera tracks the local actor. | Linux capital, local camera and obstacles captured. Windows and web pending. |
| Local mounted movement | Placeholder supplied by the asset registry. Shared centimeter prediction uses the core collision rule, with authoritative correction and facing. | Linux two-player keyboard movement captured. Matched timing and other targets pending. |
| Remote players and AOI | The same asset path and yaw. Interpolate verified lifetimes and remove absent entities when the accepted set changes. | Linux nearby remote avatar captured. AOI boundaries passed separately on real wire clients. |
| Recovery lifetime | Clear the retired avatar and load the recovered pose after the new lease and view. | Real WebSocket recovery verified. Graphical recovery and other targets pending. |
| P09 passage | A status line shows pending, rejected or aborted passage. Keep the source view while pending, and clear it on the reliable new epoch before destination rendering. | Linux client synchronization and real WebSocket round trip passed. P11 observed graphical passage on Linux and Chrome. |
| P10 combat and reward | Tab selects a visible creature, Space sends a targeted strike, and the selected lifetime has a shared ground marker. The HUD reads authoritative HP, cooldown and private wallet/receipt state. | Client synchronization tests passed. P11 observed combat and settlement on Linux and Chrome. |
| P11 route and controls | Capital and forest use shared terrain materials, cyan passage footprints and a compass label with distance. Click or Tab selects the creature. HUD panels consume pointer hits. Space strikes and R reconnects. The browser uses a local credential-file launcher. | Linux and Chrome observed movement, AOI removal, passage, combat, settlement and reconnect. Linux and Chrome rendered contingency actors after registry failure in separate fixtures. Windows, resized cases and exact cross-target comparison remain pending. |
| Local control | WASD or arrow keys move the mounted character. Focus loss sends neutral. R reconnects after closure. | Linux D and W on two focused windows verified. Arrow keys, reconnect and other targets pending. |

## Raptor Gameplay Prototype 01

| Case | Shared presentation and motion | Linux reference | Desktop Chrome | Windows |
| --- | --- | --- | --- | --- |
| Forest and framing | Checked seed 236117, ochre trail, loam clearing, shared props, teal totem and three elevated perspective presets. The camera follows with frame-independent easing and clips before terrain and prop obstructions. | A, B and C captured at 1280 × 720. Wheel zoom and the Camera B trail route exercised. | A, B and C captured at 1280 × 720. Wheel zoom and the longer trail route pending. | Pending. |
| Pilot locomotion | The registered forest raptor plays Idle and Walk with a 150 ms blend. Walk follows actual displacement and keeps root motion out of the scene. | Four Walk samples, continuous trail footage and return to Idle. | Three Walk samples at 1.40 m/s and return to Idle. | Pending. |
| Target and bite | Mouse or Tab selects the totem. Space uses local checked reach and cooldown. The accepted bite plays once and shows a contact ring and textual cue. | Click, range rejection, bite, cooldown rejection and recovery captured. | Same cases exercised with real canvas input. | Pending. |
| Diagnostics and attribution | The HUD shows current animation, speed, camera, reach, cooldown, entities and LOD. F4 toggles the panels and keeps attribution. | Visible and hidden panels captured. | Hide and restore captured. Chrome draws a native focus outline after keyboard input. Measured ECS entity counts differ by target. | Pending. |

Exact decoded colors and matched pose timing at the reference and resized
viewports remain pending. The prototype records scoped runtime results
separately for each target. [Raptor prototype evidence](../evidence/RAPTOR-PROTOTYPE-01.md)

The viewport uses the same presentation code on Linux, Windows and web.
Platform-specific WebSocket bindings and startup adapters are outside
the viewport. Record matched motion and error cases together with the
viewport, seed or fixture, tick and renderer when validating parity.

See the [P08 captures](../evidence/P08-MULTIPLAYER.md),
[P09 passage evidence](../evidence/P09-HANDOFF.md) and
[P10 combat evidence](../evidence/P10-COMBAT-REWARD.md).

[P11 platform observations](../evidence/P11-DESKTOP-PRESENTATION.md) · [P13 integrated desktop observations](../evidence/ORIGINS-FOUNDATION-REPORT.md#graphical-observations-by-target)
