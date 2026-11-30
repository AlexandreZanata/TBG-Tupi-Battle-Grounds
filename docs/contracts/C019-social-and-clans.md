# C019 — Social and clans

**ID** — `C019`

**Version** — 0.1.0

**Status** — Draft. Implementation is planned beyond the Technical Preview.

**Owner** — Origins social and identity maintainers.

**Consumers** — Authenticated characters, future group and clan interfaces, moderation, and the world service.

## Scope

Define future boundaries for party membership, clans, invitations,
permissions and moderated chat. Party and clan state do not confer
movement, combat, or location authority. The preview has no public
social services.

## Inputs and outputs

An authenticated actor may submit a membership intention naming a
stable `GroupId` or `ClanId`, a target character or invite, and the
expected membership revision where relevant. Future chat accepts a
channel and bounded content from a verified sender. Outputs are
membership state or a stable rejection, and chat delivery restricted to
the authorized audience. Server-resolved character identity follows
[C003](C003-identity-and-authority.md) and [C010](C010-accounts-and-sessions.md).

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C019-I01` | Authorize membership and role changes from the current authenticated actor and current rules. Privileged roles and private channel access require explicit grants. |
| `C019-I02` | Serialize membership transitions per group or clan. An invitation has one terminal outcome and a stale revision cannot restore removed permissions. |
| `C019-I03` | Validate channel membership at delivery. Leaving, removing, muting or blocking a participant changes the allowed audience without exposing private channel history. |
| `C019-I04` | Chat and moderation use bounded inputs, rate and queue controls, and operator authorization. Keep social failures and backlog outside the authoritative region step. |
| `C019-I05` | Social membership and message content never authorize character ownership, rewards, PvP eligibility or access to private location data. |

## Limits and open decisions

Membership counts, channel rate and length caps, role matrix, invitation
lifetime and moderation appeal rules need product and security approval.
Require those bounds before implementation and public exposure.
[C023](C023-security-and-administration.md) owns abuse controls and
[C028](C028-privacy-and-monetization.md) owns private data and retention.

## States and errors

Invitations progress pending → accepted, declined, revoked or expired.
An eligible acceptance changes membership once. Duplicate or stale
requests return the current outcome or a rejection. Leaving and removal
revoke access. Invalid channel, blocked sender, rate limiting and rejected
moderation actions return bounded public error classes.

## Concurrency and security

One service serializes relationship and permissions updates. Revalidate
authorization at consumption and at delivery where a role can change
while work is pending. Keep moderation writes distinct from player
requests. A mute, leave or removal cannot be reversed by pending chat.

## Persistence and compatibility

Future clans and membership need durable stable IDs and versioned role
rules. Party durability and chat retention remain decisions. Keep
authorized report copies limited to the moderation boundary. Neither
membership nor chat may expand Classic's runtime or data dependencies.

## Acceptance and evidence

Future fixtures must demonstrate concurrent accept/leave, denied role
escalation, stale invite rejection, delivery after permission removal,
bounded spam, and audited operator moderation. P05 defines a draft
boundary. Runtime evidence remains future.

## Planned implementation and evolution

Plan after public identity and moderation requirements are reviewed. In
a later phase, add explicit fixtures, retention policy and independent
service measurements before assigning code or publication gates.
