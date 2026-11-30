# C028 — Privacy and monetization

**ID** — `C028`

**Version** — 0.1.0

**Status** — Draft. Public identity, reporting and monetization are planned beyond the Technical Preview.

**Owner** — Origins product owner and security/privacy maintainers.

**Consumers** — Identity, operations, moderation, persistence, product reviewers and future players.

## Scope

Set development data minimization and future privacy, reporting and
monetization guardrails. The preview uses isolated local development
identities under [C010](C010-accounts-and-sessions.md). Public accounts,
checkout, billing, cash transactions and paid entitlements are outside
its scope.

## Inputs and outputs

Inputs are the minimum permitted identity, gameplay, durable receipt and
diagnostic data needed by the owning contracts. A future report is an
authorized record with purpose, subject context, restricted evidence and
operator outcome. Future entitlements may allow cosmetic presentation
only. Outputs are scoped views and documented retention, access and
deletion decisions.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C028-I01` | Collect only fields needed to authenticate, recover local identity, operate the world or verify an authorized transaction. Keep Classic data outside Origins. |
| `C028-I02` | Keep raw credentials and secrets out of telemetry, URLs, reports and Git. Limit identifiers in logs and give metrics the bounded label set in [C024](C024-observability-and-capacity.md). |
| `C028-I03` | Keep account, report, inventory and audit data private to explicitly authorized routes. Replication carries the public view defined by [C006](C006-aoi-and-replication.md). |
| `C028-I04` | Before public use, record purpose, access roles, retention, backup and deletion policy by data category. Report evidence has separate access and expiry rules. |
| `C028-I05` | Future monetization remains cosmetic. Paid or cosmetic entitlements cannot affect movement attributes, simulation eligibility, resource yields, PvE/PvP power, reward priority or competitive access. |

## Limits and open decisions

Development credential lifetime belongs to C010. Public retention windows,
report and appeal workflows, backup retention, deletion and public identity
policy require owner and security review before activation. Avoid collecting
an undefined future field in the preview. No payment metrics or external
processor is needed for these design requirements.

## States and errors

A development credential can expire or be revoked under C010. Future
private records transition collected → purpose-limited access → eligible
for deletion or restricted hold according to a defined policy. Future
reports move submitted → restricted review → resolved or closed, with
appeals as a separately approved rule. Deny unauthorized reads and omit
private details from public errors.

## Concurrency and security

Separate player access from operator access. Revalidate operator permissions
for report review and protect concurrent automated retention or redaction
jobs against overwriting a newer decision. Use approved audit events
without secrets and apply [C023](C023-security-and-administration.md).
Prevent joins between public projections and internal identity logs.

## Persistence and compatibility

Treat durable effects, revocation and required receipt identity according
to [C015](C015-persistence-and-migrations.md) and
[C016](C016-inventory-and-economy.md). Public retention design must resolve
pseudonymization and deletion without invalidating required transaction
evidence. Handle backups and later restores under
[C025](C025-delivery-and-operations.md) and review potential reappearance
of removed data ahead of public use.

## Acceptance and evidence

Future checks inspect sanitized logs, authorize report access, reject
private data from public snapshots, and compare identical gameplay with
and without a cosmetic entitlement. A public rollout requires approved
data categories and retention evidence. P05 supplies draft boundaries
and no public identity or payment operation.

## Planned implementation and evolution

Implement only local data minimization in the foundation phases. Public
identity, report moderation and cosmetic entitlements need individually
reviewed phase scopes, policies and observable tests.
