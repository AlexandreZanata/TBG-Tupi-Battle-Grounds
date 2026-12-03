# Origins open-world pilot

The outpost east exit is the pilot site. The [editable Blender master](../../asset_source/environment/ancestral_gateway_ruin/ancestral_gateway_ruin.blend) and its factory recipe generate the high- and low-detail models. The [presentation catalog](../../assets/presentation/gateways.json) selects the ruination, orientation and scale independently of the passage destination.

The [regional profiles](../../content/regions/outer-forest.json) control temperament, territory and group response. [Ground loot settings](../../content/ground-loot.json) set each species' chance, rarity overrides, a 1.50 m pickup radius, a 30 s lifetime and a limit of 128 active drops per region. The [existing reward tables](../../content/backend/loot_tables/loot_tables.json) determine item selection and quantities. The [camera guide](ORIGINS-HUNTING-CAMERA.md) lists controls and settings.

| Local check | Observed result |
|---|---|
| Blender mesh and rider envelope | The near mesh has 4,766 triangles and the distant mesh 3,258. Clipping the exported triangles against a 1.276 m wide body and a 2.889 m ridden height at the center and both 3.50 m lane offsets found no upper obstruction. The smaller outer-lane clearance beyond the body was 0.479 m. |
| Concurrent passage | Three independent mounted WebSockets used wire 1.11 with departures within 1.92 ms. Their entry offsets were −295, 5 and 305 cm. They arrived on distinct lanes, within one tick, saw one another, and reconnected with the original character identities in Outer Forest. |
| Wildlife | A capybara shot from 530 cm increased its distance by more than 150 cm, returned home after its threat left and recovered without a defeat or XP grant. A toxodon struck from the same distance advanced, damaged its attacker, and abandoned the pursuit when the attacker disconnected. A separate 20 Hz trace covering 285 positions recorded escape distance increasing from 5.30 to 9.08 m and a toxodon closing to 2.31 m before dealing 8 damage. The accompanying film distinguishes the plotted authority trajectory from native client photographs. |
| Contested physical drop | Following 11 natural juvenile capybara defeats, two simultaneous clients saw a single pelt and approached it. The bags gained zero and one pelts respectively. Both lost the ground item. |
| PostgreSQL claim | Two independent database backends contended for the same row. Exactly one claim and one inventory credit survived replay. A full nearest bag allowed the next player to collect. A shortened fixture lifetime expired without restoring the item on replay. |
| Expiry in the live world | Two clients stayed 5.80 m and 6.52 m from a naturally dropped pelt. Their last visible/first absent observations spanned 29.92 s (598 ticks) and 29.99 s (600 ticks), with no inventory credit on either account. |
| Existing farm and upgrade | The same canonical bag showed two fibers from a farmer and three herbs from a ground claim. One trade and its retry left four herbs and one trade receipt. The candidate CLI upgraded a disposable 0.5.0 account carrying 87 tokens at revision 9. A second invocation after reserving 27 tokens preserved 60 available and 27 reserved, the original account identity and a single balanced migration. |
| Populated player bag | The inventory view shows ten distinct catalog items on a deliberately stocked showcase account. A separate ordinary account earned fiber and herbs through the farmers and picked up an actual second pelt on the ground. The UI uses slot capacity and stack quantities. |
| Protocol | Ten targeted inherited wire-contract binaries and the ground-visibility binary passed. The current envelope preserves 19 historical bodies. An independently specified minimum ground frame and a crowded view exercised the new opcode. |
| Browser timing | A real WebSocket previously expired during cold WebGL startup. The client now warms the renderer before admission, retains the initial view for each epoch, and applies it using its receive time. Both the two-second C009 contract and the regression distinguishing a slow renderer from a late server baseline passed. |
| Camera and foliage | [Controls, settings and native capture evidence](ORIGINS-HUNTING-CAMERA.md). |

At the Outpost passage, one eight-second paired sample in a private 1920 × 1080 Linux display with the same mount, route and settings measured the following. The capture preceded a final adjustment to the three HUD frame backgrounds. Native ECS entities include the HUD and scenery. Public entities count simulated actors. The separate two-player test peaked at one visible drop during the claim.

| Build | Mean FPS | Frame p95 | Mean server step | Public entities at end | Render mesh entities |
|---|---:|---:|---:|---:|---:|
| Published 0.5.0 | 28.11 | 47.40 ms | 72.61 µs | 34 | 2,174 |
| Pilot | 27.32 | 47.55 ms | 74.72 µs | 35 | 2,169 |

### Desktop WebGL validation

A private Chromium session at 1600 × 900 on Intel RPL-P ran the Trunk development build against the isolated PostgreSQL authority. The first attempt exposed a terrain array interpreted as a cubemap and a fatal PBR layout error when reconnecting. The [renderer patch](../../third_party/bevy_pbr/ORIGINS-PATCH.md) aligns the visibility-range buffer used by the color and shadow passes. The client allocates a spare unsampled layer around the six original terrain layers on WebGL. In the final run at `fda7f104` neither renderer error recurred. The server received the first HELLO after 0.43 s and another after 0.02 s on manual reconnect.

> Blocked: Desktop-browser world presentation. In the original visit, on reconnect and after the rendering and mailbox fixes, the HUD reported “Server view did not become ready.” The last run received 150 world snapshots and five inventory updates across two WebSockets, but the camera area stayed empty on all 17 captures. The readiness deadline was reached during region synchronization. The contribution of local frame stalls versus delayed browser dispatch is unresolved. The game world, populated bag and first-person view are pending visual acceptance in the browser. A release-mode WebGL check and Windows visual capture remain pending.

### Deployment scope

The published client uses the earlier wire and catalogue. This candidate uses protocol 1.11, gameplay catalog revision 12 and foundation migration 7 with the existing economy inventory. A compatible restart reads the existing drop identity, winner and absolute expiry from PostgreSQL. The full-body models of future giant dinosaurs will need a passage check when those assets and footprints exist. This pilot has no measured 1,000-player result or verified Windows or desktop-browser visual parity.
