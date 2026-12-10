# ADR-0072 — Open-sky ancestral gateways

**Status** — Proposed visual tuning. Requested by the owner on 2026-12-10.
**Extends** — [ADR-0061](ADR-0061-ancestral-gateways-and-materialization.md)
and [ADR-0065](ADR-0065-world-expansion.md), C005-I06, C017, C022-I03 and C022-I06.

The three desert monuments shipped with stone, sandstone or ice overhead.
The capital, forest, basin and highland meshes already stood open. The three
desert models now have independent crowns. The sandstone sun disc sits on
each pylon, ice hangs beneath the glacial caps, and volcanic fractures and
rubble flank the obsidian piers. The factory restores the existing regional
gateway template registrations for reproducible rebuilds.

## Decision

- G1–G3 (ADR-0061) continue to apply to every placement. The trigger, arrival
  pad, transfer, placement yaw, and its relation to the authority keep their
  existing definitions. Every mount tests the route from 9 m before the field
  to 3.5 m past it.
- **G4 (C022-I03 and C022-I06, ART-010 and ART-011).** The opening extends
  to the sky inside the 4.05 m half-width of the unscaled model. Exported
  triangles from every published LOD are checked above a proposed road
  tolerance of 0.05 m for the city's buried paving. Width is carried over
  from the existing authored corridor.
- The proposed 5.50 m mounted envelope is a minimum verified volume inside
  the open road. Static published geometry was inspected in glTF space.
  The tallest current playable mount is Brontosaurus at about 3.57 m.
  Tyrannosaurus has the highest rider socket at about 2.39 m. Taking the
  higher of the mount mesh or its rider socket plus the 2.00 m maximum
  creator stature, with 0.75 m of proposed headroom, gives a 5.14 m
  static envelope before rounding up. Treat the number as proposed until
  mounted motion and traversal captures are reviewed.
- The single existing veil grows to a proposed 10.24 × 7.60 m with its
  lower edge at 0.10 m. The veil and existing motes disperse below the
  top of the quad. Existing jewel, lettering and light anchors are retained.
  Its biome palettes use the same shader and draw count. The materialization
  state machine keeps its timing and particle budget.

## Related landscape tuning

The same presentation pass extends the regional silhouette and reuses the
existing sky shader and mesh families. The proposed MID tier cap is seven
cluster bands per region, matching the largest existing profile. The proposed
trail dressings use up to 24 stations per region, 18 m nominal spacing, a
1.20 m shape radius outside the authored path half-width, and a 36 m draw
distance. They cast no shadows and stay outside the gate approaches. Review
these values against the per-tier frame budgets of ADR-0068 on native Linux.

## Evidence

The [Blender comparison](../evidence/media/origins-visual-polish-gateways/gateways-blender.jpg)
uses the same frontal camera and light. The [Linux Asset Lab comparison](../evidence/media/origins-visual-polish-gateways/gateways-asset-lab.jpg)
shows the published models under the same neutral light. That lab shows the
geometry and baked materials. The veil, destination labeling and materialization
require the world client. Mounted crossings by day and night and Windows
visual correspondence remain open.
