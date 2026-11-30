# ART-001 — Art direction

**ID** — `ART-001`

**Version** — 0.1.0

**Status** — Draft. The direction is proposed and has no approved reference asset. The owner signs off the look.

**Owner** — Project owner for the look. Origins asset maintainers for its application.

**Consumers** — Template authors, agents reviewing renders, and presentation maintainers.

## Objective and scope

Give every generated asset one visual language that reads from the elevated
camera of [C022](../../contracts/C022-rendering-and-presentation.md) and
costs little to render. It refines the direction proposed in
[game design](../../GAME-DESIGN.md) and [asset pipeline](../../ASSET-PIPELINE.md).
Anatomy numbers are in ART-002 and material rules in ART-009.

## Inputs and outputs

Inputs are the game and world design, the camera framing and the budgets in
ART-010. Outputs are the rules below and the review checklist that ART-012
applies to real renders.

## Data format

A recipe's `appearance` section selects colors and one named pattern from
the set its template declares. A template lists its patterns by stable
name. No free-form texture or shader input exists.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-001-I01` | Assets are stylized and original. They do not aim at photorealism and never copy a model, creature design, name or texture from another game or work. |
| `ART-001-I02` | The silhouette identifies the family and its facing from the elevated camera. Head, jaw, claws, tail and held items are sized for that read before fine detail is added. |
| `ART-001-I03` | Color separates the entity from the ground and from other families through value contrast first. Information never depends on hue alone (C022-I04). |
| `ART-001-I04` | Surfaces use broad color regions and simple patterns that hold at the distances in ART-010. High-frequency detail that vanishes at gameplay distance is not authored. |
| `ART-001-I05` | The same asset set serves Linux, Windows and desktop web. No target gets a different model, texture or material (C022-I01). |
| `ART-001-I06` | The setting draws on South American fantasy and nature in an original way. Real cultural symbols and sacred imagery are not used as decoration. |

## Limits and open decisions

- The palette, the pattern library, the reference lighting and the
  reference camera are open until the first canonical raptor exists (AF03).
- Proposed review distances are 8 m, 20 m and 40 m from an elevated camera
  at 1920 × 1080, matching the C022 fixture viewport.
- AAA is an aspiration for polish. No asset has reached an artistic gate.

## Compatibility

A change to the approved direction is an owner decision recorded here with
a version bump. Approved assets keep their approval for the bytes reviewed
under ART-012-I04.

## Errors

A render that fails the checklist returns the asset to its recipe or
template. It is not published as approved. A structurally valid asset may
be published with `visual_review: pending`, or with `placeholder: true`
when it is intentional stand-in art.

## Acceptance and required tests

Review real front, side, back, perspective and wireframe renders of the
exported file and real Asset Lab captures. Check silhouette and facing at
each review distance, value contrast against capital and forest ground,
pattern legibility, absence of shading artifacts at joints in every clip,
and originality. Record the reviewer, the asset hash and the captures.

## Implementation paths

Renders come from `python3 tools/assets/cli.py preview <id>` and captures
from the Asset Lab. Patterns will live with each template under
[`tools/assets/generators/`](../../../tools/assets/generators/).

## Evidence and limitations

None for look. Only two plain fixtures exist, and they are test geometry.
The preview and Asset Lab lighting are provisional.
