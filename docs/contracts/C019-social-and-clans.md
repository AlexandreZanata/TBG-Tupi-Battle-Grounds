# C019 — Social and clans

**ID** — `C019`

**Version** — 0.2.0

**Status** — Clan persistence is implemented for the Origins preview. Public chat and party behavior remain draft.

**Owner** — Origins social and identity maintainers.

**Consumers** — Authenticated characters, future group and clan interfaces, moderation, and the world service.

## Scope

The Origins preview supports persistent clan discovery, membership,
invitations, applications, role changes, a private roster, and basic
history. Clan rank and experience use authoritative World Boss settlement
data. Party and clan state do not confer movement, combat, or location
authority. Public chat remains outside this preview.

## Inputs and outputs

The preview server binds the actor and world to the current authenticated
character. Clan membership changes carry a client-generated nonzero
operation ID, the expected clan revision, and the relevant clan, target,
or invite identity. Creation uses revision zero. A player who acts on
their current clan explicitly identifies that clan. The reply contains
the current authorized projection and a stable outcome. Clan discovery
shows public tags, display names, score, and whether applications are
open. Roster, applications, and history queries resolve the current
actor's permissions on receipt. Server identity follows
[C003](C003-identity-and-authority.md) and [C010](C010-accounts-and-sessions.md).

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C019-I01` | Authorize membership and role changes from the current authenticated actor and current rules. Privileged roles and private channel access require explicit grants. |
| `C019-I02` | Serialize membership transitions per group or clan. An invitation has one terminal outcome and a stale revision cannot restore removed permissions. |
| `C019-I03` | Validate channel membership at delivery. Leaving, removing, muting or blocking a participant changes the allowed audience without exposing private channel history. |
| `C019-I04` | Chat and moderation use bounded inputs, rate and queue controls, and operator authorization. Keep social failures and backlog outside the authoritative region step. |
| `C019-I05` | Social membership and message content never authorize character ownership, rewards, PvP eligibility or access to private location data. |

## Roles and proposed limits

| Operation | Leader | Officer | Member | Recruit |
| --- | --- | --- | --- | --- |
| Read clan and roster | Yes | Yes | Yes | Yes |
| Read basic clan history | Yes | Yes | Yes | |
| Send an invitation | Yes | Yes | | |
| View and revoke pending invitations | All in clan | Own | | |
| View, approve or reject applications | Yes | | | |
| Remove a member | Officer, Member, Recruit | Member, Recruit | | |
| Assign Officer, Member or Recruit | Yes | | | |
| Edit description, emblem or application settings | Yes | | | |
| Transfer leadership to a Member or Officer | Yes | | | |
| Leave the clan | After transfer | Yes | Yes | Yes |
| Dissolve the clan | When sole member | | | |

Approved applicants and accepted invitees enter as Recruits. An officer
loses their open invitations when demoted or removed. The former leader
becomes an Officer in the same transaction that appoints the new leader.

Initial world settings in `guild_rules` are proposed. Names allow 3–32
ASCII characters and tags 2–5 ASCII letters or digits. Names collapse
spaces and compare case-insensitively. Tags are stored in uppercase and
must be unique per world. Titles reserved for game staff and control
characters are rejected. Descriptions allow 140 UTF-8 bytes and exclude
control and invisible direction marks. An emblem is a bounded content
key. The initial limit is 30 members, the creation fee is zero Tupi
Coins, and tickets expire after 72 hours using PostgreSQL time. Creation
limits and ticket lifetime can be configured per world within the
supported storage bounds. The clan retains the member limit assigned at
creation. Maximum open tickets are 16 per character and 64 per clan.

[C023](C023-security-and-administration.md) owns abuse controls.
[C028](C028-privacy-and-monetization.md) owns private data and retention.

## States and errors

Invitations and applications progress from pending to accepted, declined,
revoked or expired. Only a matching authenticated invitee or authorized
leader may accept their respective ticket. Joining any clan revokes
remaining open tickets. Leaving or removal revokes private access.
Dissolved clans retain their identities, history and reserved names;
they leave the active search and ranking.

A known retry with the original operation and payload returns the stored
outcome and current authorized clan projection. Reusing the operation
with a different payload returns a conflict. A stale clan revision
requires a fresh view and a new operation. A creation fee and its
double-entry ledger posting commit with clan creation. Vanilla client
errors remain bounded status values.

## Concurrency and security

Clan mutations run on the bounded asynchronous storage lane. They lock
character keys in ascending identity order and then lock the relevant
clan row. Membership, authorization, revision, ticket expiry and
capacity are checked in the transaction. The durable uniqueness
constraints prevent two simultaneous clans for a character and more than
one Leader in a clan. Private projections resolve current membership
instead of retrieving old private data from a receipt. Clan changes do
not affect combat authority or PvP eligibility.

## Persistence and compatibility

Migration `1007-exp-clans.sql` extends the existing guild tables, retaining
their UUIDs and memberships. Legacy clan records use their recorded leader
as founder because the earlier schema had no founder field. They can
assign a tag through leader settings. Pending and terminal tickets
and clan history have separate tables. Mutation receipts reuse
`operation_receipts`. A successful creation with a fee uses the existing
`reward_token` wallet exposed as Tupi Coins. Clan score and experience
advance independently of wallet balances and membership revisions.

## Acceptance and evidence

A focused PostgreSQL fixture exercises concurrent admission, a Recruit
attempting a role grant, an identical acceptance replay, removal and
replay after removal. The integration report records live client and
protocol evidence separately.

## Planned implementation and evolution

Future work includes party durability, moderated chat, clan achievement
policies and broader social administration. Admitting new clan
capabilities requires preserving this authorization and receipt model.
