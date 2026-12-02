# Origins open-world pilot

The outpost east exit is the pilot site. The [editable Blender master](../../asset_source/environment/ancestral_gateway_ruin/ancestral_gateway_ruin.blend) and its factory recipe generate the high- and low-detail models. The [presentation catalog](../../assets/presentation/gateways.json) selects the ruination, orientation and scale independently of the passage destination.

| Local check | Observed result |
|---|---|
| Blender mesh and rider envelope | The near mesh has 4,766 triangles and the distant mesh 3,258. Clipping the exported triangles against a 1.276 m wide body and a 2.889 m ridden height at the center and both 3.50 m lane offsets found no upper obstruction. The smaller outer-lane clearance beyond the body was 0.479 m. |
| Concurrent passage | Three independent mounted WebSockets used wire 1.11 with departures within 1.92 ms. Their entry offsets were −295, 5 and 305 cm. They arrived on distinct lanes, within one tick, saw one another, and reconnected with the original character identities in Outer Forest. |
| Wildlife | A capybara shot from 530 cm increased its distance by more than 150 cm, returned home after its threat left and recovered without a defeat or XP grant. A toxodon struck from the same distance advanced, damaged its attacker, and abandoned the pursuit when the attacker disconnected. |
| Contested physical drop | Following 11 natural juvenile capybara defeats, two simultaneous clients saw a single pelt and approached it. The bags gained zero and one pelts respectively. Both lost the ground item. |
| PostgreSQL claim | Two independent database backends contended for the same row. Exactly one claim and one inventory credit survived replay. A full nearest bag allowed the next player to collect. A shortened fixture lifetime expired without restoring the item on replay. |
| Expiry in the live world | Two clients stayed 5.80 m and 6.52 m from a naturally dropped pelt. Their last visible/first absent observations spanned 29.92 s (598 ticks) and 29.99 s (600 ticks), with no inventory credit on either account. |
| Existing farm and upgrade | The same canonical bag showed two fibers from a farmer and three herbs from a ground claim. One trade and its retry left four herbs and one trade receipt. The candidate CLI upgraded a disposable 0.5.0 account carrying 87 tokens at revision 9. A second invocation after reserving 27 tokens preserved 60 available and 27 reserved, the original account identity and a single balanced migration. |
| Populated player bag | The inventory view shows ten distinct catalog items on a deliberately stocked showcase account. A separate ordinary account earned fiber and herbs through the farmers and picked up an actual second pelt on the ground. The UI uses slot capacity and stack quantities. |
| Camera and foliage | [Controls, settings and native capture evidence](ORIGINS-HUNTING-CAMERA.md). |

At the Outpost passage, one short paired run in a private 1920 × 1080 Linux display with the same mount, route and settings measured the following. Native ECS entities include the HUD and scenery. Public entities count simulated actors. The separate two-player test peaked at one visible drop during the claim.

| Build | Mean FPS | Frame p95 | Mean server step | Public entities at end | Render mesh entities |
|---|---:|---:|---:|---:|---:|
| Published 0.5.0 | 28.11 | 47.40 ms | 72.61 µs | 34 | 2,174 |
| Pilot | 27.32 | 47.55 ms | 74.72 µs | 35 | 2,169 |

The published client uses the earlier wire and catalogue. This candidate uses protocol 1.11, gameplay catalog revision 12 and foundation migration 7 with the existing economy inventory. A compatible restart reads the existing drop identity, winner and absolute expiry from PostgreSQL. The full-body models of future giant dinosaurs will need a passage check when those assets and footprints exist. This pilot has no measured 1,000-player result or verified Windows or desktop-browser visual parity.
