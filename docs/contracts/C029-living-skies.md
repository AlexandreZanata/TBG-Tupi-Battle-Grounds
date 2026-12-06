# C029 — Living Skies

**Status** — Foundation implementation. See [status and evidence](../climate/STATUS.md).

**Owner** — Origins world authority and client presentation maintainers.

| Stable ID | Requirement |
| --- | --- |
| `C029-I01` | Each world has a durable, independently generated private seed, immutable weather epoch, clock anchor, day duration, algorithm version and climate configuration revision. Provisioning is idempotent. The authoritative process loads the state before admitting players. |
| `C029-I02` | The clock advances in constant time through downtime and empty worlds. A rate change reanchors at the virtual time under the previous rate. The running authority derives elapsed time from a monotonic clock. |
| `C029-I03` | Regional generation is deterministic and uses logical positions in a shared field. Continuous values have explicit bounds. Random streams are domain separated. The simulation evaluates forecasts per region outside combat, with no SQL or player-dependent generation in a tick. |
| `C029-I04` | The server sends a bounded `ClimateSync` after the established region barrier on entry and handoff, periodically and on significant change. It carries public world and region identity, epoch, revision, a virtual clock sample and a weather interpolation interval. Seeds and private world state stay on the server. |
| `C029-I05` | The client accepts climate only for its active world and established region epoch, in strictly increasing revision order. Handoff retains the estimated world clock and invalidates weather from the previous epoch. A fresh connection reconstructs its state from the authority. |
| `C029-I06` | The same authoritative conditions drive shared native presentation. Fog and the night visibility floor apply at each quality tier. Climate has no combat, economy or authoritative creature behavior changes in the environmental milestone. |

The [world clock and forecast design](../climate/ARCHITECTURE.md) covers data flow and units. [C007](C007-wire-protocol.md) and [C008](C008-transport-and-backpressure.md) cover the envelope and transport ordering. [C017](C017-region-handoff.md) continues to own the handoff itself.
