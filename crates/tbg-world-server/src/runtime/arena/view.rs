//! Building and pushing the private arena view: names come from public identities, ticks
//! become seconds, and a view is pushed when the arena changed or, while a bout runs, once a
//! second so its clock stays honest (`ADR-0070`, `C007` 1.34).

use std::time::Duration;

use tbg_world_core::{
    ArenaStatus, BoutKind, BoutPhase, CharacterId, EntityHandle, TICKS_PER_SECOND, Tick,
};
use tbg_world_protocol::{
    ArenaBoutRow, ArenaDuelistRow, ArenaFighterRow, ArenaInviteRow, ArenaResult, ArenaView,
    MAX_ARENA_DUELISTS, MAX_ARENA_INVITES, MAX_ARENA_NAME_BYTES, MAX_ARENA_SIDE, ServerMsg,
};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::Load;
use crate::runtime::Owner;

/// Pushes while a bout runs, so its countdown and time limit stay current.
const CLOCK_PUSH: Duration = Duration::from_secs(1);
/// The soonest a changed view is pushed again.
const MIN_PUSH: Duration = Duration::from_millis(150);

fn seconds(now: Tick, until: Tick) -> u16 {
    let ticks = until.get().saturating_sub(now.get());
    u16::try_from(ticks.div_ceil(u64::from(TICKS_PER_SECOND))).unwrap_or(u16::MAX)
}

fn wire_id(character: CharacterId) -> u64 {
    character.get().min(i64::MAX as u64)
}

impl Owner {
    /// The explorer's display name for arena rows, bounded for the wire.
    fn arena_name(&self, character: CharacterId) -> String {
        let mut name = self
            .residents
            .get(&character)
            .and_then(|r| r.public_identity.as_ref())
            .map(|p| p.profile.display_name.clone())
            .unwrap_or_else(|| format!("Explorador {}", character.get()));
        while name.len() > MAX_ARENA_NAME_BYTES {
            name.pop();
        }
        name.retain(|c| !c.is_control());
        name
    }

    /// The view `viewer` sees now, answering `result`.
    pub(super) fn arena_view(
        &mut self,
        character: CharacterId,
        handle: EntityHandle,
        result: ArenaResult,
    ) -> Option<ArenaView> {
        let region = self.world.region(handle.region)?;
        let status: ArenaStatus = region.arena_status(handle)?;
        let now = region.tick();
        let invite_row =
            |owner: &Self, other: CharacterId, invite: &tbg_world_core::ArenaInvite| {
                ArenaInviteRow {
                    invite: invite.id,
                    character_id: wire_id(other),
                    name: owner.arena_name(other),
                    group: invite.kind == BoutKind::Group,
                    seconds_left: seconds(now, invite.expires),
                }
            };
        let incoming = status
            .incoming
            .iter()
            .take(MAX_ARENA_INVITES)
            .map(|i| invite_row(self, i.from, i))
            .collect();
        let outgoing = status
            .outgoing
            .iter()
            .take(MAX_ARENA_INVITES)
            .map(|i| invite_row(self, i.to, i))
            .collect();
        let bouts = status
            .bouts
            .iter()
            .map(|b| {
                let (live, until) = match b.phase {
                    BoutPhase::Countdown { until } => (false, until),
                    BoutPhase::Live { until } => (true, until),
                };
                ArenaBoutRow {
                    bout: b.id,
                    group: b.kind == BoutKind::Group,
                    live,
                    seconds_left: seconds(now, until),
                    sides: [0, 1].map(|side| {
                        b.sides[side]
                            .iter()
                            .take(MAX_ARENA_SIDE)
                            .map(|f| ArenaFighterRow {
                                character_id: wire_id(f.character),
                                name: self.arena_name(f.character),
                                knocked: f.knocked,
                            })
                            .collect()
                    }),
                }
            })
            .collect();
        let duelists = status
            .duelists
            .iter()
            .take(MAX_ARENA_DUELISTS)
            .map(|&c| ArenaDuelistRow {
                character_id: wire_id(c),
                name: self.arena_name(c),
            })
            .collect();
        let region_id = u16::try_from(handle.region.get()).ok()?;
        let resident = self.residents.get_mut(&character)?;
        Some(ArenaView {
            epoch: resident.arena.next_epoch(),
            result,
            region_id,
            entrant: status.entrant,
            bout: status.bout,
            cooldown_seconds: status.cooldown_until.map_or(0, |t| seconds(now, t)),
            clearance_seconds: status.clearance_until.map_or(0, |t| seconds(now, t)),
            invites_off: status.invites_off,
            free_fighters: u8::try_from(status.free_fighters.len()).unwrap_or(u8::MAX),
            record: resident.arena.record,
            incoming,
            outgoing,
            bouts,
            duelists,
        })
    }

    /// Send `view` to `character` on a control slot; `false` when the session is busy.
    pub(super) fn send_arena(
        &mut self,
        character: CharacterId,
        view: ArenaView,
        now: Instant,
    ) -> bool {
        let Some(region) = self.residents.get(&character).map(|r| r.handle.region) else {
            return false;
        };
        let revision = self.world.region(region).map(|r| r.arena_revision());
        let Some(resident) = self.residents.get_mut(&character) else {
            return false;
        };
        let Some(session) = resident.session.as_ref() else {
            return false;
        };
        let Some(slot) = session.reserve_control() else {
            return false;
        };
        if !session.send(ServerMsg::Arena(view), slot, now) {
            return false;
        }
        resident.arena.sent = revision.map(|r| (region, r));
        resident.arena.last_push = Some(now);
        true
    }

    /// Per tick: load records of explorers in arena regions and push views that changed.
    pub(super) fn push_arena_views(&mut self, now: Instant) {
        let candidates: Vec<(CharacterId, EntityHandle)> = self
            .residents
            .iter()
            .filter(|(_, r)| r.session.is_some())
            .filter(|(_, r)| {
                self.world
                    .region(r.handle.region)
                    .is_some_and(|region| region.definition().arena().is_some())
            })
            .map(|(&c, r)| (c, r.handle))
            .collect();
        for (character, handle) in candidates {
            self.poll_arena_record(character);
            let Some(region) = self.world.region(handle.region) else {
                continue;
            };
            let revision = region.arena_revision();
            let busy = region
                .arena_status(handle)
                .is_some_and(|s| !s.bouts.is_empty() || s.cooldown_until.is_some());
            let Some(resident) = self.residents.get(&character) else {
                continue;
            };
            let changed = resident.arena.sent != Some((handle.region, revision));
            let since = resident.arena.last_push.map(|t| now.duration_since(t));
            let due = match since {
                None => true,
                Some(since) => (changed && since >= MIN_PUSH) || (busy && since >= CLOCK_PUSH),
            };
            if due && let Some(view) = self.arena_view(character, handle, ArenaResult::Ready) {
                self.send_arena(character, view, now);
            }
        }
    }

    fn poll_arena_record(&mut self, character: CharacterId) {
        let Ok(who) = i64::try_from(character.get()) else {
            return;
        };
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        match &mut resident.arena.load {
            Load::Idle => {
                if let Ok(rx) = self.db.try_arena_load(who) {
                    resident.arena.load = Load::Pending(rx);
                }
            }
            Load::Pending(rx) => match rx.try_recv() {
                Ok(Ok(record)) => {
                    resident.arena.record = record.unwrap_or_default();
                    resident.arena.load = Load::Done;
                    resident.arena.sent = None;
                }
                Ok(Err(_)) | Err(TryRecvError::Closed) => resident.arena.load = Load::Done,
                Err(TryRecvError::Empty) => {}
            },
            Load::Done => {}
        }
    }
}
