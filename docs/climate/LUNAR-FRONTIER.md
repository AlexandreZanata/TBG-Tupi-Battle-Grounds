# Lunar Frontier

[ADR-0044](../decisions/ADR-0044-lunar-frontier.md) · [C030](../contracts/C030-lunar-frontier.md) · [Living Skies baseline](STATUS.md)

## Audit and integration

The branch extends `6a14cc84` from Living Skies on Origins 0.8.1. The existing climate server, persisted climate seed, region barriers and client clock remain the authority path. The server now sends a quantized lunar phase offset. The client shares transmitted sunlight and moonlight among the sky dome, the directional light and the pond material. The minimap shows the hour and phase in Portuguese or English. It is part of the regular HUD hierarchy and follows F10 photo mode.

The city uses existing lamps, hearths and fittings from the Asset Factory. Shared procedural effects add flame and a capped light pool at authored locations. The Forest, Basin and Highlands retain their atmosphere and weather profiles. The water uses the existing pond shader and two shared shore materials, with the fixed glint replaced by the reflected solar and lunar directions.

The equipment audit found the existing `item_instances`, `inventory_slots`, `equipment_slots`, crafting revisions, outbox receipts and forge. A belt lantern can exercise the full crafting, ownership and fuel path without occupying a hand. Existing equipment recipes serve weapons and mount pieces, and a light instance will need its own supported workshop output and bag view. Wood, plant fiber, fiber rope, treated leather and bone plates have established acquisition paths. Ore remains unavailable. Handheld fire needs authored sockets and an authoritative hand-occupancy rule for the starter bow and other two-handed weapons.

## Phase gates

| Phase | Scope and acceptance |
| --- | --- |
| LUN00 | Reuse audit, [contracts](../contracts/C030-lunar-frontier.md), and Living Skies visual and timing baseline. |
| LUN01 | Seed-derived offset on the existing clock, canonical wire limits, migration compatibility, two sockets, handoff, restart and clock rebind checks. |
| LUN02 | Inclined continuous orbit, eight phase references, disk and terrain-scale sky rendering. Capture phase changes through the renderer. |
| LUN03 | Terrain, water, fog and shadow response. Verify phase, altitude and cloud attenuation, and preserve night visibility. |
| LUN04 | Bounded flame and light budgets using the native renderer and real scene distances. Verify pooling, fades and allocation bounds. |
| LUN05 | Asset Factory handheld models, icons, sockets and first- and third-person review. Requires LUN04 and the item and hand contracts. |
| LUN06 | Live forge outputs, owned instances, fuel projection and durable settlement, including replay, full bags and reconnect. |
| LUN07 | Authored grip and transitions for handheld lights with server-side two-handed weapon interlocks. |
| LUN08 | Belt and saddle lights with per-rig attachments, handoff and nearby player visibility. |
| LUN09 | Durable, bounded, collision-checked campfires with AOI, downtime expiry and a two-player fixture. |
| LUN10 | City sources at authored sites, deterministic dusk timing, close and distant views, and bounded native point lights. Builds on LUN04 independently of portable equipment. |
| LUN11 | Cloud, rain and wind presentation. Audio Factory soundscape and authoritative weather effects on owned light instances once LUN06–LUN09 exist. |
| LUN12 | Native Linux and Windows coverage, all profiles and sustained performance including multiple handheld lights and campfires. |

## Validation

Use [Origins validation](../VALIDATION.md) and the [Living Skies test plan](TEST-PLAN.md) with the locked Rust version and the shared two-job compilation lock. The wire and catalog now require matching builds. Use an offline `rebind-catalog` with the predecessor digest for a disposable or preview database upgrade. Keep release and installation decisions outside this work front.
