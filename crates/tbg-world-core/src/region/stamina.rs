//! Region stamina: the per-tick running decision for every character and the owner's reading (ADR-0062).

use super::RegionState;
use crate::entity::{EntityKind, Riding};
use crate::{EntityHandle, RunRules, Runner, WorldError};

impl RegionState {
    pub(crate) fn configure_running(&mut self, rules: Option<RunRules>) {
        self.run_rules = rules;
    }

    /// Running and stamina tuning in force, for the owner's reading.
    pub fn run_rules(&self) -> Option<&RunRules> {
        self.run_rules.as_ref()
    }

    /// After the input phase and before integration: each character's carrying body runs or
    /// recovers, and the other body rests (C011-I09). Order does not matter: a character's
    /// stamina reads nothing of another's.
    pub(super) fn advance_stamina(&mut self) {
        let Some(rules) = self.run_rules else {
            return;
        };
        for entity in self.entities.values_mut() {
            let alive = entity.vitals.hp > 0;
            let EntityKind::Character(actor) = &mut entity.kind else {
                continue;
            };
            let moving = alive && !actor.passage_fenced && !actor.held_direction.is_neutral();
            actor.running = match actor.riding {
                Riding::Mounted => {
                    rules.rest(Runner::Explorer, &mut actor.explorer_stamina);
                    rules.carry(Runner::Mount, &mut actor.mount_stamina, moving, actor.pace)
                }
                riding if riding.moving() => {
                    rules.rest(Runner::Mount, &mut actor.mount_stamina);
                    rules.carry(
                        Runner::Explorer,
                        &mut actor.explorer_stamina,
                        moving,
                        actor.pace,
                    )
                }
                // Climbing up or down: nobody travels and both bodies rest.
                _ => {
                    rules.rest(Runner::Explorer, &mut actor.explorer_stamina);
                    rules.rest(Runner::Mount, &mut actor.mount_stamina);
                    false
                }
            };
        }
    }

    /// The owner's reading: what is left of the carrying body's pool, with the winded flag in
    /// the top bit. Zero when the catalog has no running.
    pub fn stamina_reading(&self, handle: EntityHandle) -> Result<u16, WorldError> {
        let actor = self.entity(handle)?.character()?;
        Ok(self.run_rules.map_or(0, |rules| {
            let carrying = if actor.riding == Riding::Mounted {
                actor.mount_stamina
            } else {
                actor.explorer_stamina
            };
            carrying.to_wire(rules.stamina_max)
        }))
    }
}
