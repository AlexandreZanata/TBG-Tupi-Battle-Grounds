# Living Skies architecture

## CLM00 audit

The Origins 0.8.1 source at `29b15c76` contains the Origins crates and all four region definitions. The separate Classic desktop checkout has an older workspace. Living Skies uses the Origins base in isolation.

| Existing boundary | Reuse |
| --- | --- |
| Core RNG, catalog and embedded catalog generation | SplitMix64 mixing with separate climate domains. Typed climate authoring through the catalog digest and embedded file registry. Logical climate positions belong to the world climate definition because region scene coordinates are local. |
| PostgreSQL schema and runtime authority | Additive `0013-living-skies.sql`, offline provisioning and rebind under existing locks, startup hydration under world authority. |
| Fixed-step owner, session binding and `RegionBegin` | Independent climate deadline and one regional forecast per cache entry. Session identity and the flushed region barrier govern climate scope. |
| Binary protocol and native client sync | Bounded canonical Postcard DTO and current version policy. A separate client sampler extrapolates virtual time with the monotonic session clock. |
| Atmosphere profiles, dome and noise texture | Regional blend stays independent of continuous weather and celestial presentation. One light direction feeds the sun disk and its shadows. Reuse the existing material and cloud texture. |
| Wind, water, micro-habitats, ambient audio and fauna census | Consume the presentation sample and local scene detail in later phases. Keep roots and rigid structures fixed and retain the existing client-only fauna budget. |

## Clock and weather

The clock anchor holds a UTC timestamp, an absolute virtual phase in milliseconds and a real duration per virtual day. The virtual calendar uses 86,400,000 virtual milliseconds per day. Its initial real duration is 5,400,000 ms. A running process adds monotonic elapsed time to its startup UTC reference. After ordinary downtime, the next process computes its position directly from UTC. Offline rebind changes the anchor and duration atomically. Preserving elapsed virtual time also preserves the day counter and lunar phase.

Weather uses elapsed real time from a separate permanent world epoch, so changing the solar rate keeps fronts on their previous real timeline. The sampler evaluates a small set of fixed-point lattice corners in a moving field. Regional coordinates share the field and the authored profile changes its local baseline. Clouds, humidity, precipitation, fog, wind, storm and wetness can coexist. Wetness looks back through a finite set of earlier samples, so a late arrival reconstructs damp conditions without a local history.

The authority refreshes the cache every ten seconds and publishes every thirty seconds or when a meaningful condition change is detected. Join, reconnect and handoff publish from the cache immediately after the region barrier. The message carries the sample's absolute virtual time, real day duration, two bounded weather endpoints and elapsed real time inside the interpolation interval. Client time prediction and angular interpolation operate separately from entity view playback.

## Operations

Fresh test and preview worlds provision the row during `migrate`. Upgrade an existing preview with the current binary's offline `rebind-catalog` flow and the predecessor catalog digest, according to the [development guide](../DEVELOPMENT.md). Back up the preview database before upgrading. An older authority requires its matching catalog, protocol and database snapshot. Reverting tracked changes alone does not downgrade an applied database migration.
