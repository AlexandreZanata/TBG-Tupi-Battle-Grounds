# C001 — Product and scope

**ID** — `C001`

**Version** — 0.1.0

**Status** — Accepted for the foundation design

**Owner** — Origins product owner

**Consumers** — Gameplay and content designers, client and server implementers, reviewers, and playtesters

## Scope

Deliver a small desktop multiplayer loop in one logical shared world. A player enters mounted, travels between a capital and an exterior forest, targets and attacks an initial PvE creature, and receives a durable reward for an eligible defeat. The creature can disengage and return to its home area. The foundation demonstrates the loop with separate concurrent players and supports authenticated return to the same character.

Six regions, three creature species, PvP, trading, clans, events, an editor, public account enrollment, and mobile are future scope. The foundation does not set a public launch, ship final art, or certify commercial scale or AAA quality.

## Inputs and outputs

- Inputs include player intentions for movement, target selection and attack, approved region and entity definitions, and server-controlled passage and encounter events.
- Outputs include authoritative character and creature state, visible activity, accepted region changes, and durable reward results. Rejections leave the appropriate prior authoritative state in place.

## Invariants

| ID | Rule |
| --- | --- |
| `C001-I01` | Players inhabit one logical world. Each character and encounter has one authoritative state regardless of client or region visibility. |
| `C001-I02` | The minimum journey links one capital and one exterior region with one initial mount and one initial creature species. |
| `C001-I03` | Players express intentions. The server resolves movement, targeting, damage, encounter outcomes, and rewards. |
| `C001-I04` | An eligible defeat grants at most one reward per entitlement defined by the gameplay and economy contracts. A retry can recover the prior outcome. |
| `C001-I05` | Linux is the desktop presentation reference. Windows and desktop web must express the same gameplay and presentation contract, with evidence scoped to each target. |
| `C001-I06` | Origins uses its own original setting, presentation, content, and runtime. The preserved Classic remains separate. |

## Limits and open decisions

The initial camera is elevated. The visual direction proposes stylized South American fantasy, forest, and settlement cues. The precise mount and creature designs, names, attack balance, reward values, and desktop graphical budgets are decided by the relevant content, gameplay, and presentation contracts. AAA is an aspiration for polish.

## States and errors

The first journey is entry → mounted traversal → region passage → target engagement → disengagement or defeat → eligible durable reward. Invalid targets and unavailable passages are reported as rejections. A reward pending persistence remains pending to the player. A return after disconnect loads the same character identity.

## Concurrency and security

Concurrent players can observe and affect the same encounter through server-owned rules. Clients receive only the public state they need. Classic services, identities, and databases are outside the Origins trust boundary.

## Persistence and compatibility

The foundation targets durable character continuity and rewards. The gameplay, economy, and recovery contracts define their write and retry semantics. The world can later grow across more regions without dividing the player population into independent logical worlds.

## Acceptance and evidence

A later integrated playtest must demonstrate the capital-to-forest loop, two concurrent players observing one authoritative encounter, a creature return, a valid defeat, and one durable reward despite retry. Each desktop target needs observational evidence. P03 supplies specification evidence only.

## Planned implementation and evolution

P06 establishes the workspace, P07–P10 build durable runtime and gameplay, P11 exercises desktop parity, and P13 consolidates evidence. See [game design](../GAME-DESIGN.md), [world design](../WORLD-DESIGN.md), and the [contract index](INDEX.md).
