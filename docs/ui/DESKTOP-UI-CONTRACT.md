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
| P09 passage | A status line shows pending, rejected or aborted passage. Keep the source view while pending, and clear it on the reliable new epoch before destination rendering. | Linux client synchronization and real WebSocket round trip passed. Graphical passage and other targets pending. |
| P10 combat and reward | Tab selects a visible creature, Space sends a targeted strike, and the selected lifetime has a shared ground marker. The HUD reads authoritative HP, cooldown and private wallet/receipt state. | Client synchronization tests passed. Graphical and cross-target execution pending. |
| Local control | WASD or arrow keys move the mounted character. Focus loss sends neutral. R reconnects after closure. | Linux D and W on two focused windows verified. Arrow keys, reconnect and other targets pending. |

The viewport uses the same presentation code on Linux, Windows and web.
Platform-specific WebSocket bindings and startup adapters are outside
the viewport. Record matched motion and error cases together with the
viewport, seed or fixture, tick and renderer when validating parity.

See the [P08 captures](../evidence/P08-MULTIPLAYER.md),
[P09 passage evidence](../evidence/P09-HANDOFF.md) and
[P10 combat evidence](../evidence/P10-COMBAT-REWARD.md).
