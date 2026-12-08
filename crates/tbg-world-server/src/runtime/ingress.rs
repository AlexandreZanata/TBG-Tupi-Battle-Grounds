//! Runtime session admission, input staging, region stepping, snapshot fanout, and checkpoint dispatch.

use std::collections::BTreeMap;
use std::sync::Arc;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CombatAction, EntityLife, WorldId,
};
use tbg_world_protocol::ResultCode;
use tokio::time::Instant;

use crate::persistence::{StoredCharacter, VersionedIdentity, Wallet};

use super::checkpoint::{Completion, Dispatch, Location};
use super::life::finish_respawn;
use super::progress::Progress;
use super::reward::{MAX_PENDING_REWARDS, ReservedReward};
use super::session::{CloseReason, Operation, Projection, Session, SessionState};
use super::{
    ADMISSIONS, Admission, AdmitError, Applied, CredentialExpiry, DISCONNECT_GRACE, INPUTS, Owner,
    Resident, Staged, detach, queue_movement, spawn_admitted,
};

const APPLICATIONS_PER_SESSION: usize = 2;

impl Owner {
    pub(super) fn admit_ready(&mut self, now: Instant) {
        for _ in 0..ADMISSIONS {
            let Ok(admission) = self.admissions.try_recv() else {
                break;
            };
            let Admission {
                peer,
                appearance,
                identity,
                public_identity,
                wants_player_identities,
                account_session,
                stored,
                stabled,
                carriage_revision,
                wallet,
                expires_at,
                reply,
                roster,
                belt,
                gear,
                customization,
                outfit,
                life,
                carried_weapons,
                entitled_weapons,
            } = admission;
            if reply.is_closed() {
                continue;
            }
            let result = if self.gate.accepting() && !expires_at.expired(now) {
                self.admit(
                    stored,
                    &stabled,
                    roster.as_deref(),
                    (belt, gear, customization, carried_weapons, entitled_weapons),
                    (outfit, life),
                    carriage_revision,
                    wallet,
                    expires_at,
                    now,
                    (appearance, identity),
                    (public_identity, wants_player_identities),
                    account_session,
                    peer,
                )
            } else {
                Err(AdmitError::Busy)
            };
            let _ = reply.send(result);
        }
    }

    fn admit(
        &mut self,
        stored: StoredCharacter,
        stabled: &[(String, u32)],
        roster: Option<&[tbg_world_core::RosterEntry]>,
        (belt, gear, customization, carried_weapons, entitled_weapons): (
            Option<Vec<tbg_world_protocol::WeaponCard>>,
            Vec<tbg_world_protocol::GearCard>,
            Vec<crate::persistence::customization::MountState>,
            u16,
            u16,
        ),
        (outfit, life): (
            Option<(u32, Vec<tbg_world_protocol::WearCard>)>,
            Option<crate::persistence::life::StoredLife>,
        ),
        carriage_revision: u64,
        wallet: Wallet,
        expires_at: CredentialExpiry,
        now: Instant,
        (appearance, identity): (u8, Option<crate::persistence::accounts::StoredIdentity>),
        (public_identity, wants_player_identities): (Option<VersionedIdentity>, bool),
        account_session: Option<[u8; 32]>,
        peer: Option<super::cutover::Peer>,
    ) -> Result<Session, AdmitError> {
        if stored.world != WorldId::FIRST || !self.db.is_available() {
            return Err(AdmitError::Unavailable);
        }
        self.rebuild_landing(&stored, stabled, roster, now)?;
        let already_resident = self.residents.get(&stored.character);
        let fresh = already_resident.is_none();
        let wallet = already_resident.map_or(wallet, |resident| {
            if resident.wallet.revision > wallet.revision {
                resident.wallet
            } else {
                wallet
            }
        });
        let handle = match already_resident {
            Some(resident) => {
                if stored.region != resident.handle.region
                    || !resident.location.can_reattach(stored.revision)
                {
                    return Err(AdmitError::InvalidLocation);
                }
                resident.handle
            }
            None => spawn_admitted(&mut self.world, &stored, stabled, roster)?,
        };
        // ECO04: the belt is the carried instances; live wear of a resident is kept.
        let install = already_resident.is_none_or(|r| carriage_revision >= r.carriage_revision);
        if install && belt.is_none() {
            let catalog_weapons = self
                .world
                .region(handle.region)
                .ok_or(AdmitError::InvalidLocation)?
                .catalog_weapon_mask();
            self.world
                .set_entitled_weapons(handle, entitled_weapons)
                .map_err(|_| AdmitError::InvalidLocation)?;
            self.world
                .set_carried_weapons(handle, carried_weapons & catalog_weapons & entitled_weapons)
                .map_err(|_| AdmitError::InvalidLocation)?;
        }
        let tick = self
            .world
            .region(handle.region)
            .ok_or(AdmitError::InvalidLocation)?
            .tick();
        let lease = match self.world.attach_control(handle) {
            Ok(lease) => lease,
            Err(_) => {
                if already_resident.is_none() {
                    let _ = self.world.despawn(handle);
                }
                return Err(AdmitError::Unavailable);
            }
        };
        let (mut state, session) = SessionState::open(
            lease,
            wallet,
            expires_at,
            tick,
            Arc::clone(&self.gate),
            self.ingress.clone(),
        );
        state.hot_peer = peer;
        // ADR-0031, ADR-0052: what the region holds at admission is what PostgreSQL holds.
        let stored_experience = self
            .world
            .region(handle.region)
            .and_then(|region| region.character_mount_experience(handle).ok())
            .unwrap_or_default();
        state.wants_player_identities = wants_player_identities;
        state.publish_climate(self.climate.as_ref());
        let restored_styles =
            super::customization::restore(self.catalog.mount().customization(), customization);
        let resident = self
            .residents
            .entry(stored.character)
            .or_insert_with(|| Resident {
                appearance: super::appearance::AppearanceState::new(now),
                public_identity: None,
                farm: None,
                vault: None,
                market: None,
                ranch: None,
                ranch_board: None,
                workshop: None,
                carriage_revision,
                handle,
                location: Location::new(&stored, now),
                session: None,
                retired_at: None,
                passage: None,
                transfer: None,
                wallet,
                combat_retained_until: None,
                respawn_control: None,
                respawn_reservation: None,
                progress: Progress::new(stored_experience, now),
                armory: Default::default(),
                gear: Default::default(),
                customization: restored_styles.clone(),
                customization_pending: None,
                life: Default::default(),
                outfit: Default::default(),
                lawless: Default::default(),
                discovery: Default::default(),
                chronicles: Default::default(),
                arena: Default::default(),
            });
        resident.lawless.on_session_reattach();
        resident.discovery.on_session_reattach();
        resident.chronicles.on_session_reattach();
        for (mount_id, style) in restored_styles {
            if resident
                .customization
                .get(&mount_id)
                .is_none_or(|current| style.revision > current.revision)
            {
                resident.customization.insert(mount_id, style);
            }
        }
        if install
            && let Some(belt) = &belt
            && !Self::install_belt(&mut self.world, resident, belt)
        {
            return Err(AdmitError::InvalidLocation);
        }
        // A new session receives the belt and the life view on its first tick.
        resident.armory.forget_sent();
        resident.life.forget_sent();
        let character = stored.character;
        if let Some(previous) = resident.session.replace(state) {
            previous.revoke(CloseReason::Superseded);
        }
        resident
            .appearance
            .attach(appearance, account_session, identity);
        if let Some(identity) = public_identity {
            resident.update_player_identity(identity);
        }
        resident.retired_at = None;
        resident.wallet = wallet;
        resident.carriage_revision = resident.carriage_revision.max(carriage_revision);
        resident.combat_retained_until = None;
        // ECO05: an explorer entering the world wears its dinosaurs' gear from the start; a
        // resident keeps its live gear and wear.
        if fresh && !gear.is_empty() && !self.install_spawned_gear(character, gear) {
            return Err(AdmitError::InvalidLocation);
        }
        // ADR-0056: the outfit, after the dinosaurs' gear and before the life it raises.
        if fresh
            && let Some(outfit) = outfit
            && !self.install_spawned_outfit(character, outfit)
        {
            return Err(AdmitError::InvalidLocation);
        }
        // A new session receives the outfit view (and its walking step) on its first ticks.
        if let (Some(resident), Ok(who)) = (
            self.residents.get_mut(&character),
            i64::try_from(character.get()),
        ) {
            Self::reload_outfit(&self.db, &self.ground, resident, who);
        }
        // ECO06: the stored health and record, after the gear that sets the maxima.
        if fresh && let Some(life) = life {
            self.install_spawned_life(character, life, now);
        }
        Ok(session)
    }

    pub(super) fn revoke_closed(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            if let Some(reason) = resident
                .session
                .as_ref()
                .and_then(|session| session.close_reason(now))
            {
                detach(&mut self.world, resident, now, reason);
            }
        }
    }

    pub(super) fn take_inputs(&mut self) {
        for _ in self.pending.len()..INPUTS {
            let Ok(input) = self.input_rx.try_recv() else {
                break;
            };
            self.pending.push_back(input);
        }
        self.record_input_backlog();
    }

    pub(super) fn stage_inputs(&mut self, now: Instant) -> Vec<Staged> {
        self.finish_appearances(now);
        self.finish_farmers(now);
        self.finish_vaults(now);
        self.finish_markets(now);
        self.finish_ranches(now);
        self.finish_workshops(now);
        self.finish_gear(now);
        self.finish_customization(now);
        self.finish_outfits(now);
        let dyes = self.dye_count();
        let mut staged = Vec::new();
        let mut counts = BTreeMap::new();
        for _ in 0..self.pending.len() {
            let Some(input) = self.pending.pop_front() else {
                break;
            };
            let character = input.session.character();
            let Some(resident) = self.residents.get_mut(&character) else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            let route = session.lease;
            if route.binding() != input.session {
                continue;
            }
            let count = counts.entry(character).or_insert(0);
            if resident.farm.is_some()
                || resident.vault.is_some()
                || resident.market.is_some()
                || resident.ranch.is_some()
                || resident.workshop.is_some()
                || resident.gear.pending.is_some()
                || resident.customization_pending.is_some()
                || resident.outfit.pending.is_some()
                || resident.life.holds_input()
                || resident.appearance.pending()
                || *count >= APPLICATIONS_PER_SESSION
            {
                self.pending.push_back(input);
                continue;
            }
            let tick = self
                .world
                .region(resident.handle.region)
                .and_then(|region| region.tick().checked_next());
            let operation = tick.and_then(|tick| {
                session.prepare(&input, &self.catalog, tick, resident.transfer.is_some())
            });
            if let Some(operation) = operation {
                if let Operation::Vault { revision, action } = operation {
                    match super::vault::Pending::start(
                        &self.db,
                        session,
                        input,
                        (self.world.region(route.entity().region), &self.ground),
                        revision,
                        action,
                    ) {
                        Ok(p) => resident.vault = Some(p),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::Craft {
                    revision,
                    catalog,
                    action,
                } = operation
                {
                    let coats = super::workshop::coats(&self.catalog, &self.ground);
                    match super::workshop::Pending::start(
                        &self.db,
                        session,
                        input,
                        (
                            self.world.region(route.entity().region),
                            &self.ground,
                            coats,
                        ),
                        (revision, catalog, action),
                    ) {
                        Ok(p) => resident.workshop = Some(p),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::Life { revision, action } = operation {
                    let started = match action {
                        tbg_world_protocol::LifeAction::Wanted { page }
                            if resident.life.board.is_none() =>
                        {
                            super::life_service::Board::start(&self.db, session, input, page)
                                .map(|b| resident.life.board = Some(b))
                        }
                        tbg_world_protocol::LifeAction::Wanted { .. } => {
                            Err((input, ResultCode::Busy))
                        }
                        _ if resident.life.pending.is_some() => Err((input, ResultCode::Busy)),
                        _ => super::life_service::Pending::start(
                            &self.db,
                            session,
                            input,
                            (self.world.region(route.entity().region), &self.ground),
                            (revision, action),
                        )
                        .map(|p| resident.life.pending = Some(p)),
                    };
                    if let Err((input, result)) = started {
                        staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        });
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::Outfit { revision, action } = operation {
                    let started = if resident.outfit.pending.is_some() {
                        Err((input, ResultCode::Busy))
                    } else {
                        super::outfit::Pending::start(
                            &self.db,
                            session,
                            input,
                            (self.world.region(route.entity().region), &self.ground, dyes),
                            (revision, action),
                        )
                        .map(|p| resident.outfit.pending = Some(p))
                    };
                    if let Err((input, result)) = started {
                        staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        });
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::MountGear { revision, action } = operation {
                    match super::mount_gear::Pending::start(
                        &self.db,
                        session,
                        input,
                        (self.world.region(route.entity().region), &self.ground),
                        (revision, action),
                    ) {
                        Ok(p) => resident.gear.pending = Some(p),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::MountCustomize(intent) = operation {
                    let started = match self.world.region(route.entity().region) {
                        Some(region) => super::customization::Pending::start(
                            &self.db,
                            session,
                            region,
                            &self.catalog,
                            input,
                            intent,
                        ),
                        None => Err((input, ResultCode::Busy)),
                    };
                    match started {
                        Ok(pending) => resident.customization_pending = Some(pending),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::Market {
                    revision,
                    prices,
                    action,
                } = operation
                {
                    match super::market::Pending::start(
                        &self.db,
                        session,
                        input,
                        (self.world.region(route.entity().region), &self.ground),
                        (revision, prices, action),
                    ) {
                        Ok(p) => resident.market = Some(p),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::Ranch { revision, action } = operation {
                    match super::ranch::Pending::start(
                        &self.db,
                        session,
                        input,
                        (self.world.region(route.entity().region), &self.ground),
                        (revision, action),
                    ) {
                        Ok(p) => resident.ranch = Some(p),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                if let Operation::Farm {
                    farmer,
                    operation,
                    revision,
                } = operation
                {
                    let role = self
                        .world
                        .region(route.entity().region)
                        .and_then(|r| r.farmer_in_reach(route, farmer));
                    match super::farmers::Pending::start(
                        &self.db,
                        session,
                        input,
                        (farmer, operation, revision),
                        role,
                    ) {
                        Ok(p) => resident.farm = Some(p),
                        Err((input, result)) => staged.push(Staged {
                            input,
                            operation: Operation::Resolve(result),
                            route,
                        }),
                    }
                    *count += 1;
                    continue;
                }
                let operation = if let Operation::Appearance(slot) = operation {
                    match resident
                        .appearance
                        .select(&self.db, character, slot, now, input)
                    {
                        super::appearance::Started::Pending => {
                            *count += 1;
                            continue;
                        }
                        super::appearance::Started::Immediate(input, result) => {
                            staged.push(Staged {
                                input,
                                operation: Operation::Resolve(result),
                                route,
                            });
                            *count += 1;
                            continue;
                        }
                    }
                } else {
                    queue_movement(&mut self.world, route, input.seq, operation)
                };
                staged.push(Staged {
                    input,
                    operation,
                    route,
                });
                *count += 1;
            } else {
                self.health.rejected_commands = self.health.rejected_commands.saturating_add(1);
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
        staged
    }

    pub(super) fn advance_regions(
        &mut self,
        staged: &[Staged],
        due: Instant,
    ) -> Option<(Applied, Vec<ReservedReward>)> {
        let mut results = BTreeMap::new();
        let mut passages = Vec::new();
        let mut reserved = Vec::new();
        let mut defeats = Vec::new();
        let mut life_events = Vec::new();
        let mut oldest_spawn_due_ticks = 0;
        for (index, &region) in self.regions.iter().enumerate() {
            let started = Instant::now();
            let tick = self.world.region(region)?.tick().checked_next()?;
            let actions = staged
                .iter()
                .filter_map(|item| match item.operation {
                    Operation::Attack(target) if item.route.entity().region == region => {
                        Some(CombatAction {
                            candidate: AttackCandidate {
                                lease: item.route,
                                seq: item.input.seq,
                                target,
                            },
                            kind: AttackKind::Melee,
                        })
                    }
                    Operation::Shoot(target) if item.route.entity().region == region => {
                        Some(CombatAction {
                            candidate: AttackCandidate {
                                lease: item.route,
                                seq: item.input.seq,
                                target,
                            },
                            kind: AttackKind::Ranged,
                        })
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let step = self
                .world
                .step_with_hunting(region, tick, &actions, &mut |event| {
                    if self.ground.queued.len() + reserved.len() * 4 >= 192 {
                        return false;
                    }
                    if !event.encounter {
                        return true;
                    }
                    if self.rewards.len() + reserved.len() >= MAX_PENDING_REWARDS {
                        return false;
                    }
                    let Some(job) = self
                        .residents
                        .get(&event.lease.character())
                        .and_then(|resident| resident.session.as_ref())
                        .and_then(|session| {
                            ReservedReward::reserve(&self.db, &self.catalog, session, event)
                        })
                    else {
                        return false;
                    };
                    reserved.push(job);
                    true
                })
                .ok()?;
            if let Some(event) = step.encounter_event {
                let counter = &mut self.health.encounter_events[event as usize];
                *counter = counter.saturating_add(1);
            }
            oldest_spawn_due_ticks = oldest_spawn_due_ticks.max(step.oldest_spawn_due_ticks);
            passages.extend(step.passage_entries);
            for event in &step.defeats {
                self.ground.queued.extend(self.ground.hunting.roll(event));
            }
            defeats.extend(step.defeats);
            life_events.extend(step.life_events);
            self.arena.collect(region, step.arena_events);
            self.health.ticks = self.health.ticks.saturating_add(1);
            for item in step.movement_results {
                let result = if item.resolution.is_ok() {
                    ResultCode::Accepted
                } else {
                    ResultCode::RuleRejected
                };
                results.insert((item.lease, item.client_seq), result);
            }
            for result in step.attack_results {
                let code = match result.outcome {
                    AttackOutcome::Applied => ResultCode::Accepted,
                    AttackOutcome::Busy => ResultCode::Busy,
                    AttackOutcome::UnknownTarget => ResultCode::UnknownTarget,
                    AttackOutcome::RuleRejected => ResultCode::RuleRejected,
                };
                results.insert((result.candidate.lease, result.candidate.seq), code);
            }
            if let Some((_, timing)) = self.health.region_timings.get_mut(index) {
                timing.record(due, started, Instant::now());
            }
            if let (Some(totals), Some(state)) = (
                self.health.region_contacts.get_mut(index),
                self.world.region(region),
            ) {
                totals.record(state.contact_stats());
            }
        }
        self.health.creature_oldest_spawn_due_ticks = oldest_spawn_due_ticks;
        // ADR-0067: kill objectives and the killer's guaranteed quest drop (C-O05).
        for event in &defeats {
            self.chronicle_defeat(event);
        }
        self.collect_passages(passages);
        self.settle_life_events(life_events, Instant::now());
        reserved.retain(|job| defeats.contains(&job.event));
        Some((results, reserved))
    }

    pub(super) fn resolve(&mut self, staged: Vec<Staged>, applied: &Applied, now: Instant) {
        for Staged {
            input,
            operation,
            route,
        } in staged
        {
            let character = input.session.character();
            let valid_route = self
                .residents
                .get(&character)
                .and_then(|r| r.session.as_ref())
                .is_some_and(|s| s.lease == route);
            if !valid_route {
                continue;
            }
            let operation = match operation {
                Operation::WorldEvent { action } => {
                    Operation::Resolve(self.start_world_event(character, action, now))
                }
                Operation::Caravan { revision, action } => {
                    Operation::Resolve(self.start_caravan(character, revision, action))
                }
                Operation::Clan { revision, action } => {
                    Operation::Resolve(self.start_clan(character, revision, action))
                }
                Operation::Chat { action } => {
                    Operation::Resolve(self.handle_chat(character, action, now))
                }
                Operation::LootBag { action } => {
                    Operation::Resolve(self.start_loot_bag(character, action))
                }
                Operation::Party { action, .. } => {
                    Operation::Resolve(self.start_party(character, action))
                }
                Operation::Discovery { revision, action } => {
                    Operation::Resolve(self.start_discovery(character, revision, action, now))
                }
                Operation::Chronicles { revision, action } => {
                    Operation::Resolve(self.start_chronicles(character, revision, action, now))
                }
                Operation::Arena { action } => {
                    Operation::Resolve(self.start_arena(character, route, action, now))
                }
                other => other,
            };
            let Some(resident) = self.residents.get_mut(&character) else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if session.lease != route {
                continue;
            }
            let result = match operation {
                Operation::Move { .. }
                | Operation::Ride { .. }
                | Operation::Loadout { .. }
                | Operation::Attack(_)
                | Operation::Shoot(_) => applied.get(&(route, input.seq)).copied(),
                Operation::Appearance(_)
                | Operation::Farm { .. }
                | Operation::Vault { .. }
                | Operation::Market { .. }
                | Operation::Ranch { .. }
                | Operation::MountGear { .. }
                | Operation::MountCustomize(_)
                | Operation::Outfit { .. }
                | Operation::Life { .. }
                | Operation::Craft { .. }
                | Operation::WorldEvent { .. }
                | Operation::Caravan { .. }
                | Operation::Clan { .. }
                | Operation::Chat { .. }
                | Operation::LootBag { .. }
                | Operation::Party { .. }
                | Operation::Discovery { .. }
                | Operation::Chronicles { .. }
                | Operation::Arena { .. } => None,
                Operation::Resolve(result) => Some(result),
                Operation::Resync(_) => Some(ResultCode::Accepted),
            };
            if result != Some(ResultCode::Accepted) {
                self.health.rejected_commands = self.health.rejected_commands.saturating_add(1);
            } else {
                // ADR-0067: rides, loadouts and strikes the simulation applied.
                let region = route.entity().region;
                let events = super::chronicles::operation_events(&operation);
                for (kind, target, qty) in events {
                    self.chronicles
                        .emit_kind(character, kind, &target, qty, Some(region));
                }
            }
            if input.overloaded && result == Some(ResultCode::Busy) {
                self.health.overload_rejections = self.health.overload_rejections.saturating_add(1);
            }
            let refresh_climate = matches!(operation, Operation::Resync(_));
            if !result.is_some_and(|result| session.resolve(input, operation, result, now)) {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            } else if refresh_climate {
                session.publish_climate(self.climate.as_ref());
            }
        }
    }

    pub(super) fn project(&mut self, now: Instant) {
        let any_due = self.residents.values().any(|resident| {
            let Some(session) = resident.session.as_ref() else {
                return false;
            };
            self.world
                .region(resident.handle.region)
                .is_none_or(|region| session.will_project(region))
        });
        if !any_due {
            return;
        }
        let appearances = self
            .residents
            .values()
            .map(|r| {
                let look = super::session::Look {
                    wire: r.appearance.wire(),
                    custom: r.appearance.custom(),
                    public: r.public_identity.clone(),
                };
                (r.handle, look)
            })
            .collect();
        let mount_styles = super::customization::public_styles(self);
        // Candidates and public rows are built once per pass and shared by every view.
        let mut pass = super::session::ProjectionPass::default();
        for resident in self.residents.values_mut() {
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            let projection = match self.world.region(resident.handle.region) {
                Some(region) => {
                    let projection =
                        session.publish(region, &self.catalog, &appearances, &mut pass);
                    if matches!(projection, Projection::Published(_)) {
                        session.publish_stable(region, &self.catalog, now);
                        session.publish_looks(&appearances, now);
                        session.publish_player_identities(&appearances, now);
                        session.publish_mount_styles(&mount_styles, now);
                        session.publish_attires(region, now);
                    }
                    projection
                }
                None => Projection::Failed,
            };
            match projection {
                Projection::Idle => {}
                Projection::Published(rows) => {
                    self.health.views_projected = self.health.views_projected.saturating_add(1);
                    self.health.view_rows_total =
                        self.health.view_rows_total.saturating_add(rows as u64);
                    self.health.view_rows_max = self.health.view_rows_max.max(rows);
                }
                // C006-I07: never send a partial set. Close and report the fault.
                Projection::Failed => {
                    self.health.view_failures = self.health.view_failures.saturating_add(1);
                    // The detach changes the world the pass has cached.
                    pass = super::session::ProjectionPass::default();
                    detach(&mut self.world, resident, now, CloseReason::Detached);
                }
            }
        }
    }

    pub(super) fn apply_player_identities(&mut self) {
        for _ in 0..ADMISSIONS {
            let Ok((character, identity)) = self.identities.try_recv() else {
                break;
            };
            if let Some(resident) = self.residents.get_mut(&character) {
                resident.update_player_identity(identity);
            }
        }
    }

    pub(super) fn confirm_checkpoints(&mut self, now: Instant) {
        for (&character, resident) in &mut self.residents {
            match resident
                .location
                .poll(&mut self.world, character, resident.handle, now)
            {
                Completion::Idle => {}
                Completion::Committed => {
                    if resident.retired_at.is_some() {
                        resident.retired_at = Some(now + DISCONNECT_GRACE);
                    }
                }
                Completion::Recovered(entity) => {
                    resident.handle = entity;
                    resident.retired_at = Some(now + DISCONNECT_GRACE);
                    self.health.checkpoint_recoveries =
                        self.health.checkpoint_recoveries.saturating_add(1);
                }
                Completion::Respawned(stored) => {
                    if finish_respawn(&mut self.world, resident, stored, now) {
                        if let Some(session) = resident.session.as_mut() {
                            session.publish_climate(self.climate.as_ref());
                        }
                        self.health.player_respawns = self.health.player_respawns.saturating_add(1);
                    } else {
                        self.health.checkpoint_failures =
                            self.health.checkpoint_failures.saturating_add(1);
                    }
                }
                Completion::Failed => {
                    self.health.checkpoint_failures =
                        self.health.checkpoint_failures.saturating_add(1);
                }
            }
            if resident.location.fenced() {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }

    pub(super) fn dispatch_checkpoints(&mut self, now: Instant, final_checkpoint: bool) {
        self.sync_armories(now, final_checkpoint);
        self.sync_life(now, final_checkpoint);
        let mut retired = Vec::new();
        for (&character, resident) in &mut self.residents {
            if resident.transfer.is_some() {
                continue;
            }
            let Some(region) = self.world.region(resident.handle.region) else {
                continue;
            };
            let Ok(entity) = region.entity_view(resident.handle) else {
                continue;
            };
            if let Ok(mounts) = region.character_mount_experience(resident.handle) {
                resident
                    .progress
                    .sync(&self.db, character, resident.handle, &mounts, now);
            }
            let position = entity.pose.position;
            let defeated = entity.life == EntityLife::Defeated;
            let expired = resident.vault.is_none()
                && resident.customization_pending.is_none()
                && resident.chronicles.settled()
                && resident.retired_at.is_some_and(|deadline| now >= deadline)
                && !region.retained_combat(resident.handle)
                && resident.armory.settled(region, resident.handle);
            if expired && !defeated && !resident.location.unconfirmed(position) {
                retired.push((character, resident.handle));
                continue;
            }
            if defeated && !final_checkpoint && !resident.location.fenced() {
                continue;
            }
            let mode = if final_checkpoint {
                Dispatch::Drain
            } else if expired {
                Dispatch::Departure
            } else {
                Dispatch::Periodic
            };
            if !resident.location.dispatch(
                &self.db,
                character,
                resident.handle,
                position,
                now,
                mode,
            ) {
                self.health.checkpoint_failures = self.health.checkpoint_failures.saturating_add(1);
            }
            if resident.location.fenced() {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
        for (character, handle) in retired {
            if self.world.despawn(handle).is_ok() {
                if let Some(mut removed) = self.residents.remove(&character)
                    && let Some(slot) = removed.respawn_reservation.take()
                {
                    let _ = self.world.release_character_reservation(slot);
                }
            }
        }
    }
}
