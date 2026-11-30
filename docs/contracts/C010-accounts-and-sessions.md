# C010 — Accounts and sessions

**ID** — `C010`

**Version** — 0.1.0

**Status** — Partially implemented. P07 delivers durable development credentials and generation-fenced lease takeover. Notification of active sessions after out-of-process revocation remains pending.

**Owner** — Origins identity and session service within the authoritative server.

**Consumers** — Local development tools, transport, simulation owners, persistence, and client synchronization.

## Scope

Bind one authenticated local connection to an existing durable character in the Technical Preview. Define credential issuance and lifecycle, lease replacement, revocation, disconnect grace, and reconnect. Public registration, password and email flows, third-party identity providers, and publicly routable development authentication are outside the preview.

## Inputs and outputs

An explicitly enabled test server or authorized local tool issues a `DevCredential` containing 32 bytes from a cryptographically secure random source. The server binds the credential record to a `WorldId` and `CharacterId`, expiry instant, and revocation state. Only the local issuing channel returns the raw token to its intended tester. A connection presents it in the versioned handshake under C007 and C023.

The session registry verifies the credential and resolves the durable character and current owner. On success it exposes an internal lease with the authenticated connection, `WorldId`, `CharacterId` and `SessionGeneration` from C003. Subsequent packets carry intentions, with the acting identity resolved from that server-held binding. The client receives a region bootstrap under C007 and C009.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C010-I01` | Development authentication defaults to off. Enabling it requires an explicit flag and a loopback bind. Accept only loopback peers and apply the exact browser-origin policy in C023. |
| `C010-I02` | Verify a valid server-issued credential before establishing a lease. A name, `CharacterId`, client assertion, or proxy header cannot authenticate the caller. |
| `C010-I03` | Store only a one-way cryptographic token digest and the record needed to authorize, expire or revoke it. Keep raw tokens outside URLs, normal logs, diagnostic output, metrics, Git and gameplay payloads. |
| `C010-I04` | Allow one current lease and one durable character instance per `(WorldId, CharacterId)`. Serialize successful takeover, revocation and detach. Replace an active lease by advancing `SessionGeneration` and invalidating the previous binding. |
| `C010-I05` | Check the current connection binding and generation before enqueue and again at owner application. Compare and clear using the generation a close callback observed so an old callback cannot detach a newer lease. |
| `C010-I06` | On valid reconnect, attach the same durable character to its current or recovered owner. Reset control to neutral and establish a fresh view. Preserve the single ownership rule during transfers, concurrent reconnects and recovery. |
| `C010-I07` | On detach, stop movement and reject new attacks for the detached character. An already-committed combat interaction remains authoritative under C012 until its lifecycle resolves. Keep admissions charged for the retained character and its public entity. |

## Limits and open decisions

Credentials contain exactly 32 random bytes. The proposed preview policy permits a maximum 24-hour lifetime from issuance and prohibits silent renewal. A lease cannot outlast its credential. Check expiry against server-controlled service time independent of simulation ticks.

Propose a 10-second disconnect grace for base reconnect tolerance. Grace permits reattachment and does not preserve the old generation's control. [C012](C012-combat-and-life-cycle.md) specifies bounded combat retention for characters still in an already-committed encounter after basic grace. A disconnected character in retained combat remains an authoritative resident with charged admission. C024 sets connection budgets and C023 sets handshake and abuse limits.

## States and errors

Credentials move from issued to valid, expired or revoked. They may be presented again within their valid lifetime. Rotation or revocation requires the issuer to invalidate the previous credential independently of replacing a connection lease. A handshake moves unauthenticated → credential verified → active lease after character resolution and owner admission. Rejected credentials, unavailable character state or admission failure confer no lease and leave any current authorized lease intact.

An active lease becomes superseded, revoked, expired or disconnected. On disconnect, release control and start grace. An authenticated reconnect competes for a new lease on the same character. At the tick boundary, reset held movement for the new lease before applying new intents. On grace expiry, retire inactive residency when the gameplay lifecycle permits. A stale packet or callback never renews a lease or clears the active one. Public handshake rejections use bounded generic responses to reduce account or character enumeration.

## Concurrency and security

The registry serializes changes per character and the region owner applies its control effects at tick boundaries. Carry the original lease generation on queued commands, timers and callbacks. An authenticated replacement advances generation only after the target character route can be acquired. A callback can clear its own lease only through an exact compare-and-clear operation.

Use a domain-separated one-way digest such as SHA-256 for opaque high-entropy tokens. Restrict digest access to the identity boundary and use constant-time comparison for any direct digest match. Return raw credentials only through the intentional local handoff. Keep browser credentials transient in memory during the preview. Validate the actual socket peer, with no authority delegated to forwarded headers. C023 defines the Origin allow-list and operational secret handling.

## Persistence and compatibility

Credential binding, expiry and revocation must survive if a credential is expected to work across process restarts. Handle durable verification and record updates through C015. On a persistence outage, reject a new attach when the authority cannot verify the credential or character. Never create a replacement character from a missing or unreadable record. Lease, queue and view state are transient. Restart issues a fresh connection lease and begins with durable character identity and revisions rather than restoring old control or wire sequences.

## Acceptance and evidence

P07 exercised local credential issuance, rejection of invalid, expired
and revoked credentials, and session takeover over WebSocket. A late
disconnect from the previous generation left the replacement in control. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).

Verification remains pending for notification of already-connected sessions
after offline credential revocation, reconnect during storage outages, and
retention during active combat. P08/P09 exercise view resets and transfers.

## Planned implementation and evolution

P07 implements the local credential and lease boundary in the world server. P08 and P09 exercise it with protocol and route changes. Public account onboarding requires a separate security and service review covering credential lifecycles, abuse, TLS and operator controls. See [identity](C003-identity-and-authority.md), [security](C023-security-and-administration.md), and the [contract index](INDEX.md).
