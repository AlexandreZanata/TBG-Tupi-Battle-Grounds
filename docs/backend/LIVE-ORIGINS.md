# Updating an online Origins world

The desktop client keeps its public WebSocket to the gameplay edge. Caddy terminates TLS. The edge forwards the current binary protocol to the active world over a private Unix socket. PostgreSQL grants the authority lock to one process at a time. The client, the running authority, and the persistent edge have separate lifetimes.

## Choose an update

Build the two desktop packages and the dedicated Linux artifact from the same tag. The dedicated artifact contains the server, the edge executable, and `release-contract.json`. Deploy that descriptor together with the authenticated gameplay catalog and the tagged operations scripts. Verify the bundle's checksum manifest before promotion.

| Result from `release_contract.py plan` | What promotion can do |
| --- | --- |
| `client-only` | Leave the authority and sockets running. Players can download the client from the desktop UI and choose when to restart their own app. |
| `live-handoff` | Use the compatible wire, catalog, SQL schema and handoff formats to restore the next authority from its predecessor. Keep the public edge running. |
| `incompatible` | Keep the current release serving while the candidate is staged. Changing an active player's protocol, stored rules or catalog requires a tested adapter or a later transition once the legacy world is empty. Coordinate publication of the desktop packages with that transition. |

The descriptor uses the input sources and locked transitive server dependencies. A compiler, server implementation or server dependency change therefore requires a handoff even when the operator keeps the same gameplay catalog. An implementation change in the permanently connected edge can ship in the artifact. Replacing the *running edge* requires draining its own connections. The edge ABI version must advance when changing its private framing incompatibly.

## What crosses the handoff

The edge holds new admissions and buffers bounded, sequenced inputs. The old simulation reaches a tick boundary, resolves in-flight durable operations, flushes character revisions and exports the world together with the sessions. Its image includes region runs, RNG, entity generations, HP, rider state, AI, timers, pending inputs and the outgoing reliable stream. The image is local to the service and checksummed. It contains sensitive one-time resume tickets and belongs outside logs, packages, attachments and HTTP routes.

The replacement obtains the authority lock, checks the image format and catalog, reconstructs spatial indexes and restores residents. Every surviving edge connection must present its own ticket and generation before commit. Detailed filesystem and sequence guarantees are in the [authority checkpoint contract](LIVE-AUTHORITY-HANDOFF.md). The edge only forwards uncommitted input sequences. Existing connections keep their public handshake. Simulation ticks can briefly pause while ownership changes. Measure that pause and the largest gap in gameplay snapshots separately from failed requests or disconnected players.

A postponed catalog change retains its candidate and retries under the promotion lock when the world is empty. A newly arriving player is accounted for again inside the admission barrier. For a deployment that changes the public wire or the private edge ABI, provide an adapter before promoting it.

The 0.4.1 authority preceded the gameplay edge. Its initial bootstrap holds new public connections and proceeds after existing upstream sockets drain. A compatible release running behind the edge can use the active-session handoff. A machine, network or database outage has a different failure boundary from a planned application deployment.

## Desktop and release order

On Linux and Windows the launcher and in-game Settings let the user check, download and then explicitly restart that client. The updater verifies the official archive digest and per-file checksums and prepares it separately from the running copy. Local account data and settings remain in their profile directories. Publish a new authoritative catalog on the server before exposing a desktop package that requires it. After publishing both archives, generate the landing manifest from their official hashes and sizes.
