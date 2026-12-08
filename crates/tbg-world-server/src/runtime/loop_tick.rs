//! Authoritative server fixed-tick loop, graceful drain, overload tracking, and health metrics.

use std::time::Duration;

use tbg_world_core::RegionState;
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

use super::drain::Drain;
use super::handoff::Handoff;
use super::reward::PendingReward;
use super::session::CloseReason;
use super::{AdmitError, DrainReport, Owner, STEP, detach, position};

const CATCH_UP_STEPS: usize = 2;
const OVERLOAD_TICKS: u64 = 8;
const OVERLOAD_LIMIT: Duration = Duration::from_secs(5);

impl Owner {
    pub(super) async fn run(mut self, mut shutdown: watch::Receiver<bool>) -> DrainReport {
        let mut next_tick = Instant::now() + STEP;
        let mut drain = Drain::Running;
        let mut overloaded_since = None;
        loop {
            if drain.running() {
                tokio::select! {
                    biased;
                    _ = shutdown.changed() => {
                        if self.sealed() {
                            return DrainReport {clean:true,unconfirmed_checkpoints:0,unconfirmed_transfers:0,unconfirmed_rewards:0};
                        }
                        self.start_drain();
                        drain = Drain::start(Instant::now());
                    }
                    _ = sleep_until(next_tick) => {}
                }
            } else {
                sleep_until(next_tick).await;
            }

            let now = Instant::now();
            if drain.running() && self.poll_hot(now) {
                self.publish_health(now);
                next_tick = now + STEP;
                continue;
            }
            let debt = now.saturating_duration_since(next_tick).as_millis() / STEP.as_millis();
            if debt >= u128::from(OVERLOAD_TICKS) {
                self.gate.set_overloaded(true);
                let since = *overloaded_since.get_or_insert(now);
                if drain.running() && now.duration_since(since) >= OVERLOAD_LIMIT {
                    self.start_drain();
                    drain = Drain::start(now);
                }
            } else {
                self.gate.set_overloaded(false);
                overloaded_since = None;
            }

            for _ in 0..CATCH_UP_STEPS {
                let now = Instant::now();
                if now < next_tick {
                    break;
                }
                self.confirm_checkpoints(now);
                self.advance_transfers(now);
                self.advance_rewards(now);
                self.advance_ground(now, drain.running() && self.gate.accepting());
                self.advance_lawless(now, drain.running() && self.gate.accepting());
                self.advance_discovery(now, drain.running() && self.gate.accepting());
                self.advance_chronicles(now, drain.running() && self.gate.accepting());
                self.advance_arena(now, drain.running() && self.gate.accepting());
                self.expire_combat_retention(now);
                self.dispatch_respawns(now);
                self.freeze_for_checkpoints(&mut drain, now);
                if !drain.checkpointing() && !self.advance_timed(next_tick) {
                    return self.finish(false, now);
                }
                let now = Instant::now();
                self.freeze_for_checkpoints(&mut drain, now);
                if !drain.checkpoints_expired(now) {
                    self.dispatch_checkpoints(now, drain.checkpointing());
                }
                self.publish_health(now);
                if drain.checkpointing() {
                    let confirmed = self.unconfirmed_count() == 0
                        && self.unconfirmed_transfers() == 0
                        && self.rewards.is_empty()
                        && !self.ground.busy()
                        && self.armories_settled()
                        && self.lives_settled()
                        && self.discoveries_settled()
                        && self.chronicles_settled()
                        && self.arenas_settled();
                    if let Some(clean) =
                        drain.outcome(now, confirmed, self.checkpoints_can_progress())
                    {
                        return self.finish(clean, now);
                    }
                    next_tick = now + STEP;
                    break;
                }
                next_tick += STEP;
            }
            if drain.running() {
                self.update_climate(Instant::now());
            }
            tokio::task::yield_now().await;
        }
    }

    fn start_drain(&mut self) {
        self.gate.set_draining(true);
        self.admissions.close();
        self.input_rx.close();
        while let Ok(admission) = self.admissions.try_recv() {
            let _ = admission.reply.send(Err(AdmitError::Busy));
        }
    }

    fn finish(&mut self, clean: bool, now: Instant) -> DrainReport {
        self.start_drain();
        self.stop_sessions(now);
        self.publish_health(now);
        DrainReport {
            clean,
            unconfirmed_checkpoints: self.unconfirmed_count(),
            unconfirmed_transfers: self.unconfirmed_transfers(),
            unconfirmed_rewards: self.rewards.len() + self.ground.unsettled_spawns(),
        }
    }

    fn freeze_for_checkpoints(&mut self, drain: &mut Drain, now: Instant) {
        if drain.begin_checkpoints(now, self.ingress_drained()) {
            // Held directions cannot advance the world while storage settles the final samples.
            self.stop_sessions(now);
        }
    }

    fn advance_timed(&mut self, next_tick: Instant) -> bool {
        let now = Instant::now();
        let lag = now.saturating_duration_since(next_tick);
        if lag >= STEP {
            self.health.delayed_ticks = self.health.delayed_ticks.saturating_add(1);
        }
        let succeeded = self.advance(now, next_tick);
        if succeeded {
            self.record_step(next_tick, now);
        }
        succeeded
    }

    /// C024-I01: processing time for one completed step, including its outputs.
    fn record_step(&mut self, due: Instant, started: Instant) {
        let timing = &mut self.health.owner_timing;
        timing.record(due, started, Instant::now());
        self.health.steps = timing.processing.samples;
        self.health.step_micros_total = timing.processing.total_micros;
        self.health.step_micros_max = timing.processing.max_micros;
        self.health.lag_micros_total = timing.lag.total_micros;
        self.health.lag_micros_max = timing.lag.max_micros;
    }

    fn ingress_drained(&self) -> bool {
        self.pending.is_empty() && self.input_rx.is_empty()
    }

    fn advance(&mut self, now: Instant, due: Instant) -> bool {
        self.revoke_closed(now);
        self.start_passages(now);
        self.admit_ready(now);
        self.apply_player_identities();
        self.take_inputs();
        let staged = self.stage_inputs(now);
        let Some((results, defeats)) = self.advance_regions(&staged, due) else {
            return false;
        };
        self.resolve(staged, &results, now);
        self.dispatch_defeats(defeats, now);
        self.project(now);
        true
    }

    fn checkpoints_can_progress(&self) -> bool {
        self.db.checkpoint_authority_available()
            && (self.ground.busy()
                // ECO04: a weapon's wear is still being written.
                || !self.armories_settled()
                // ECO06: a life write or request is still settling.
                || !self.lives_settled()
                || self.rewards.iter().any(PendingReward::can_progress)
                || self.residents.values().any(|resident| {
                    if let Some(transfer) = &resident.transfer {
                        transfer.can_progress()
                    } else {
                        resident.location.in_flight()
                            || position(&self.world, resident.handle).is_some_and(|position| {
                                resident.location.eligible_final_write(position)
                            })
                    }
                }))
    }

    fn unconfirmed_count(&self) -> usize {
        self.residents
            .values()
            .filter(|resident| {
                resident.transfer.is_none()
                    && position(&self.world, resident.handle)
                        .is_none_or(|position| resident.location.unconfirmed(position))
            })
            .count()
    }

    fn unconfirmed_transfers(&self) -> usize {
        self.residents
            .values()
            .filter(|resident| resident.transfer.as_ref().is_some_and(Handoff::unconfirmed))
            .count()
    }

    pub(super) fn record_input_backlog(&mut self) {
        self.health.queued_commands = self.pending.len() + self.input_rx.len();
        self.health.input_backlog_max = self
            .health
            .input_backlog_max
            .max(self.health.queued_commands);
    }

    fn publish_health(&mut self, now: Instant) {
        self.health.accepting = self.gate.accepting();
        self.health.draining = self.gate.is_draining();
        self.health.overloaded = self.gate.is_overloaded();
        self.health.residents = self.residents.len();
        self.health.transfers_pending = self.unconfirmed_transfers();
        self.health.rewards_pending = self.rewards.len();
        self.health.public_entities = self.world.regions().map(RegionState::entity_count).sum();
        self.health.reserved_characters = self
            .world
            .regions()
            .map(RegionState::reserved_character_count)
            .sum();
        self.record_input_backlog();
        let mut sessions = 0usize;
        let mut queued = 0usize;
        let mut deepest = 0usize;
        let mut in_flight = 0usize;
        let mut max_age = Duration::ZERO;
        for resident in self.residents.values() {
            if let Some(session) = resident.session.as_ref() {
                sessions += 1;
                let depth = session.reliable_backlog();
                queued += depth;
                deepest = deepest.max(depth);
            }
            if resident.location.in_flight() {
                in_flight += 1;
            }
            if let Some(pos) = position(&self.world, resident.handle) {
                let age = resident.location.dirty_age(pos, now);
                if age > max_age {
                    max_age = age;
                }
            }
        }
        self.health.sessions = sessions;
        self.health.reliable_backlog = queued;
        self.health.reliable_backlog_max = self.health.reliable_backlog_max.max(deepest);
        self.health.checkpoint_in_flight = in_flight;
        self.health.oldest_dirty_checkpoint_ms =
            u64::try_from(max_age.as_millis()).unwrap_or(u64::MAX);
        self.reporter.send_replace(self.health.clone());
    }

    fn stop_sessions(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            detach(&mut self.world, resident, now, CloseReason::Draining);
        }
    }
}
