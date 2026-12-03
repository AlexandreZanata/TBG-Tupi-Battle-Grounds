//! Farm fauna territory respawn cadence and elite variant promotion (ADR-0024).

use crate::combat::after;
use crate::entity::{EntityKind, FaunaMember};
use crate::{Facing, Tick};

use super::super::RegionState;
use super::state::Plan;

/// Spawn attempts per due member and tick before it waits for the next tick.
const SPAWN_ATTEMPTS: usize = 8;

impl RegionState {
    /// The territory paces respawns; the first population fills at once.
    pub(super) fn respawn_member(&mut self, territory: usize, slot: usize, tick: Tick) {
        let state = &self.territories[territory];
        let member = state.members[slot].clone();
        let initial = member.respawn_at == Some(Tick::ZERO);
        if !initial && tick < state.next_spawn {
            return;
        }
        let population = &state.populations[member.population];
        let elite = population.elite.is_some()
            && population.since_elite.saturating_add(1) > population.elite_every
            && !state.elite_alive();
        let species = if elite {
            population.elite.clone()
        } else {
            Some(population.regular.clone())
        };
        let Some(species) = species else {
            return;
        };
        for _ in 0..SPAWN_ATTEMPTS {
            let position = self.random_spot(territory, species.walk.half_extent_cm());
            let body = species.body(position, Facing::North);
            if !body.clear_terrain(&self.definition) || self.overlaps_animal(None, body) {
                continue;
            }
            // Capacity or placement failures retry on a later tick.
            let Ok(handle) = self.spawn(
                EntityKind::Fauna(FaunaMember { territory, slot }),
                position,
                &species.key,
                species.walk,
                species.max_hp,
            ) else {
                return;
            };
            let state = &mut self.territories[territory];
            let population = &mut state.populations[member.population];
            population.since_elite = if elite {
                0
            } else {
                population.since_elite.saturating_add(1)
            };
            if !initial {
                state.next_spawn = after(tick, state.spawn_interval).unwrap_or(tick);
            }
            let member = &mut state.members[slot];
            member.handle = Some(handle);
            member.elite = elite;
            member.nest = Some(position);
            member.waypoint = None;
            member.replan_at = None;
            member.blocked_since = None;
            member.chase_until = Tick::ZERO;
            member.next_charge = Tick::ZERO;
            member.respawn_at = None;
            member.plan = Plan::Graze;
            self.graze(territory, slot, tick);
            return;
        }
    }
}
