# Living Skies roadmap

The [ADR](../decisions/ADR-0043-living-skies.md) and [contract](../contracts/C029-living-skies.md) govern the track. The [status](STATUS.md) records actual verification. Acceptance targets the native Linux and Windows game, with Linux as visual reference.

| Phase | Scope and dependency | Acceptance and evidence | Risk and rollback |
| --- | --- | --- | --- |
| CLM00 | Audit, architecture, contracts, content and baseline | Map point owners and record reproducible baseline scenarios and platform metrics | Isolate the Origins branch. Existing environment captures supply the initial visual reference. |
| CLM01 | Persistent clock and seed after CLM00 | Same seed and anchor after real database restart. Clock advances during downtime and remains continuous on a rate change. | Upgrade offline. Restore the prior database and catalog together on rollback. |
| CLM02 | Procedural field and regional catalog after CLM01 | Deterministic replay, bounded output, close samples in neighboring coordinates and continuity at time-window edges. | Keep old algorithm and tuning versioned. Review catalog bounds before rebinding. |
| CLM03 | Multiplayer wire and client sample after CLM01–02 | Canonical bounded frames, correct scope for two sockets, passage and reconnect. Match client and server on wire and digest. | Roll out the server and its matching clients together. Use the prior version set if rolling back. |
| CLM04 | Continuous sun and atmosphere after the authority gate | Reproducible native sunrise/noon/sunset captures, matching sun disk and shadows, uninterrupted regional blends. | Revert presentation while retaining the clock. |
| CLM05 | Moon, stars and legible night after CLM04 | Native captures at new/full moon, midnight and twilight from both cameras. | Keep one shadow caster. Revert the night presentation independently of authority. |
| CLM06 | Cloud, fog and regional weather presentation after CLM04–05 | Cloud motion without offset jumps or new textures, fog tests across tiers and cloud passages. | Retain the existing layered procedural sky. |
| CLM07 | Rain, wetness, wind and water after CLM06 | Check indoor shelter, nearby precipitation, water response, entity/material counts and frame cost. | Keep bounded local effects and shared materials. |
| CLM08 | Lightning, soundscape and flash accessibility after CLM07 | Deterministic event timing, no double playback on reconnect, reduced-flash behavior and stable crossfades. | Disable high-intensity presentation independently of weather. |
| CLM09 | Explorer City light and emissives after CLM04 | Native dusk and dawn routes, explicit light budgets, legible silhouettes. | Preserve existing models and use shared emissive materials. |
| CLM10 | Client fauna activity after CLM06 and CLM08 soundscape | Census changes gradually across dawn, dusk and weather. Population and memory stay bounded. | Return the client census to its existing profile. |
| CLM11 | Focused multiplayer, performance and visual consolidation | [Test plan](TEST-PLAN.md). Record real frame samples and separate native target outcomes. | Profile regressions before growing effect budgets. |
