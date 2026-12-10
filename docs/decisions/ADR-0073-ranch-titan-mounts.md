# ADR-0073 — Playable titan mounts and mount-only ranch stock

**Status** — Proposed tuning and visual review. The owner requested this Origins phase on
2026-12-10 and authorized delivery on a separate GitHub branch for review against `main`.
**Extends** — [ADR-0034](ADR-0034-owned-stable-and-vault.md),
[ADR-0040](ADR-0040-mount-gear.md), [ADR-0044](ADR-0044-dynamic-body-contact.md),
[ADR-0051](ADR-0051-grand-frontier-ranch.md), [ADR-0052](ADR-0052-dinosaur-commerce.md)
and [ADR-0072](ADR-0072-open-sky-gateway-presentation.md).

## Identity and acquisition

- **RANCH-A1 (C011-I01, C011-I07, C014 and C016).** Every stocked coat resolves to a
  rideable, published definition in its exhibit family. Raptor uses the starter
  definition. Parasaurolophus and Triceratops use the existing starter lines.
  Tyrannosaurus and Brontosaurus each gain three fixed coat appearances with the
  same base stats within their family. Each purchase
  transfers the listed individual with its seed, genes, experience and life record
  through the existing atomic custody and receipt transaction.
- **C007.** The original titan mount keys and their ordinals 45 and 46 are retained.
  Ordinals 83–88 identify the three Tyrannosaurus coats and three Brontosaurus coats in
  catalog order. The released bandit and Creature Lab ordinals are retained. The existing
  catalog digest negotiation coordinates the client and server. Gameplay catalog revision
  33 and backend bundle revision 19 carry the content; wire 1.34 and migration 1022 remain
  the current protocol and schema boundaries.
- The titans use one playable form per coat. Individual levels use the existing growth
  rules. A size progression would need new fitted saddles, ride animations, contact
  volumes and corridor evidence. The wild titans retain their boss definitions.
- The trader sells the fitted Tyrannosaurus and Brontosaurus saddles for 480 and 520 Tupi
  Coins. The Mount Artisan can craft, repair and upgrade the fitted saddles. A ranch
  purchase does not include a saddle. The equipment transaction uses the coat's existing
  family rig, irrespective of the coat or the awarded genes.

## Proposed fit and movement

| Family | Rest GLB length × width × height | Navigation half extent | Capsule radius, rear and front offset (cm) | Side landing offset |
| --- | ---: | ---: | --- | ---: |
| Tyrannosaurus | 7.464 × 1.230 × 2.467 m | 67 cm | (53, −47, 77), (31, 77, 259) | 93 cm |
| Brontosaurus | 12.464 × 1.620 × 3.585 m | 86 cm | (81, −72, 85), (48, 85, 145) | 112 cm |

The footprint clears the measured resting width with roughly 5 cm extra on each side.
Dynamic contact projects the Rex torso and head and the Brontosaurus torso and base
of the neck onto the ground plane. The high neck and flexible tail tips are visually
present and stay outside the contact hull. Static traversal, dynamic contact, art and
attack reach remain separately defined. The published body sizes were retained.

**C011-R1/R3, C011-I09.** Use the existing integer speed and stamina rules. The
landing offset is at least the sum of the mount footprint, rider footprint and 4 cm.
Check candidate landings against the parked body's own capsules in dynamic contact.
Point-and-click climbing uses the same proposed side distance. The Brontosaurus's
ordinary forward strike plays its forefoot stomp. Boss action clips retain their
published server-driven selection.

The straight-on mounted walk/run sweep at the authored 30 Hz measured 1.41 m wide
and 3.33 m tall for the Rex, and 2.91 m wide and 3.80 m tall for Brontosaurus.
With 30 cm per side and 75 cm overhead the proposed straight-through clearances are
2.01 × 4.08 m and 3.51 × 4.55 m. Brontosaurus's pivot reaches 6.63 m across and its
tail sweep reaches 9.90 m across, so those motions require extra room in the plaza.
The gateway test continues to require a usable approach from 9 m before to 3.5 m after
the pylons, with an open top under ADR-0072.

## Proposed ranch tuning

| New open family | Capacity | Initial stock | Restock in seconds | Level weights 1/2/3 | Base price (TC) |
| --- | ---: | ---: | ---: | --- | ---: |
| Parasaurolophus | 3 | 1 | 6,300 | 70/20/10 | 300 |
| Triceratops | 3 | 1 | 7,200 | 70/20/10 | 300 |
| Tyrannosaurus | 2 | 1 | 10,800 | 75/20/5 | 1,500 |
| Brontosaurus | 2 | 1 | 14,400 | 75/20/5 | 1,800 |

The baseline titan prices represent about 1.4–3.6 hours of the reported 500–1,100
TC/hour forest income, before individual rarity, level and separate equipment.
The ADR-0052 material conversion still rounds bundles up to the required price.
Buyback remains disabled. The sum of the seven family capacities is exactly 24
offers, inside the admitted 8-family bound, with the existing 16-slot private
roster. The original three families retain their capacities and price terms.

**RANCH-A2/A3/A4 (C005-I03, C005-I06, C022-I03).** The west Brontosaurus pen is
34 × 22 m, with 15.60 m between the two slots. The east Tyrannosaurus pen is
28 × 20 m, with 13.00 m between slots. Proposed display scales are 0.95 and 1.00
respectively. The Brontosaurus's longer radius shares the 8 m visitor inspection
distance with the front fence and the stop behind it. The closed display pens
are authored obstacles, outside the existing structures and traversal lanes.
Their double leaves have an 8 m and 6 m span respectively, with 7.72 m and 5.72 m
between the masonry footings. The proposed reinforced timber and iron fence heights
are 4.2 m and 3.8 m. Model slots, exterior inspection points, service and feeder
positions have bounded clearances. The public 10 m ranch gate is separate.

The new obstacles can overlap a position saved under revision 32. Run the
`rebind-catalog` test with the candidate on an isolated restored database before
any deployment. The command applies the rebind on success and rolls back on
invalid placements. See the owner report for the predecessor digest and invocation.
