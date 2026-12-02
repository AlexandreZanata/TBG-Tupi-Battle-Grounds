# Origins hunting camera

The V key and the PT-BR and en-US Settings panel switch between ThirdPerson and FirstPerson. Both views use the same local lifetime, equipped weapon, AOI, action queue, server cooldown and authoritative reload animation. Click or Space shoots at an eligible subject under the center dot. V enters the first-person view immediately during play. Esc, focus loss, the tactical map and modal panels release the cursor. The next click in the world recaptures it.

The camera resolves the head of the equipped rider or the humanoid on foot. It offsets the eye from the joint, uses the posed climbing trajectory when mounting or dismounting, and filters ordinary vertical displacement. The standard skin, gun, forearm and off-hand IK remain in the scene. A cached first-person index buffer omits triangles weighted to the head and neck of the local rig. Returning to third person restores the original handle. Other clients retain the complete original skin.

Settings persist the horizontal field of view, sensitivity, upper and lower pitch limits, look smoothing, secondary movement, stabilization and view-switch duration. Use the setting-name button to choose a field and the adjacent minus or plus button to adjust it. Defaults are 85° horizontal, 0.115° per mouse count, 73° down, 76° up, 15 ms of look smoothing, 18% secondary movement, 78% stabilization and a 240 ms transition. The vertical perspective adapts to the actual window aspect ratio. The third-person offset is 7.65 m up and 10.60 m behind its focus.

Only primitives using a crown material participate in the third-person obstruction check. The renderer tests the segment from the camera to the local actor against each nearby crown's transformed bounds. Obstructing leaves ease into a screen-door fade, then recover when the sight line clears. Opaque trunk primitives and the original shadow pass remain intact. Trees share their meshes and a bounded set of material variations.

## Asset inspection

A skin-weight inspection of all six playable GLBs found zero removed triangles with majority hand or finger influence. Each LOD0 retained all 440 such triangles. The two LODs keep their original index buffers for other players. The native trace is opt-in through `TBG_CAMERA_TRACE=/absolute/path/view.ndjson`. It samples camera position, heading, local mask state, AOI target and faded crown counts at approximately 10 Hz. It does not record authentication material.

## Linux validation

A real native client connected to a disposable 1.11 authority through a transparent loopback observer. The 1920 × 1080 Xvfb display used an RTX 4060 with Vulkan, an isolated profile and muted audio. The second shooting take used client SHA-256 `554e5eaa023d3002f78ff857d3d204b135c5d371d13712a85588bb8ab99fcee9`.

| Check | Observation |
| --- | --- |
| Mounted, starter raptor | Both hand joints and the Besta muzzle projected inside the native frame at rest. The raptor neck remained visible. Shot sequence 1 reduced a toxodon's HP from 60 to 52 on tick 14470. The authority emitted Reload for sequence 1. |
| Dismounted | F replaced the mount perspective with the same player's walking human. Both hand joints and the muzzle projected into the frame at rest. Shot sequence 2 reduced a capybara's HP from 20 to 12 on tick 14666. Reload for sequence 2 and its left-hand movement were visible. |
| Free look and camera-relative movement | Eye heights were 2.307 m mounted and 1.662 m on foot in the separate limit take. Both reached −73° down and +76° up and turned 165.60° with the same lateral drag. Turning and pressing W moved the mounted player from (10.25, −17.52) to (10.73, −17.03) m. |
| UI capture and preferences | The bag and settings released the pointer. Clicking the bag and recapturing after closing it generated zero shot intentions. The private profile recorded FirstPerson. V restored the complete local skin, ordinary pointer and third-person view. |
| Canopy | Approaching a tree faded three crown primitives among 393. Leaving the sight line restored those three and brought the fading count back to zero. Its trunk still rendered. |

The first take exposed poor weapon framing in the existing authored aim pose. The final take uses the existing anatomical arm solver to raise the actual grip to the eye line in first person. Resting projected wrist coordinates were (1043, 975) and (1264, 838) mounted, and (1052, 971) and (1316, 794) on foot. The wrist can dip below the frame during a reload. Hands follow their authored reach and the weapon's existing motion. The live shooting take used the Besta. The other five equipment slots share the first-person grip path and their existing weapon-specific strokes.

The initial native library check completed in 31.20 seconds. Four camera tests, a sighted-grip regression, the crown-segment case, the settings roundtrip and both gateway cases passed. The separate inventory filter also passed. Native evidence is in `camera-live02/{summary.json,view.ndjson,wire.ndjson,contact.jpg}`, the full-resolution PNGs alongside it and `camera-range/summary.json` in the Linux QA bundle. Windows and browser visual correspondence are pending.
