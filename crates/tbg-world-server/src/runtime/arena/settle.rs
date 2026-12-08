//! Finished bouts become durable statistics and Chronicles progress (`ADR-0070`): every bout is
//! written once by its key; arena objectives count only bouts that went live long enough and
//! never the same opponents twice in a row, so arranged fights cannot farm quests.

use tbg_world_backend::content::QuestObjectiveKind;
use tbg_world_core::{ArenaEvent, BoutKind, BoutRecord, CharacterId, RegionId};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::SETTLE_ATTEMPTS;
use crate::persistence::arena::BoutSettle;
use crate::runtime::Owner;

/// A bout counts for objectives only after this much live fighting past the countdown.
const MIN_LIVE_TICKS: u64 = 100;

fn target(kind: BoutKind) -> &'static str {
    match kind {
        BoutKind::Duel => "duel",
        BoutKind::Group => "group",
    }
}

fn wire(character: CharacterId) -> i64 {
    i64::try_from(character.get()).unwrap_or(i64::MAX)
}

impl Owner {
    pub(in crate::runtime) fn arenas_settled(&self) -> bool {
        self.arena.settled()
    }

    /// Per tick: settle the arena events the regions reported, write finished bouts, and push
    /// arena views to explorers in arena regions.
    pub(in crate::runtime) fn advance_arena(&mut self, now: Instant, running: bool) {
        for (region, event) in std::mem::take(&mut self.arena.inbox) {
            match event {
                ArenaEvent::Entered { character } => self.chronicles.emit_kind(
                    character,
                    QuestObjectiveKind::ArenaEnter,
                    "field",
                    1,
                    Some(region),
                ),
                ArenaEvent::Knockout { .. } => {}
                ArenaEvent::BoutFinished(record) => self.finish_arena_bout(region, record),
            }
        }
        self.write_arena_bouts();
        if running {
            self.push_arena_views(now);
        }
    }

    fn finish_arena_bout(&mut self, region: RegionId, record: BoutRecord) {
        let countdown = self
            .world
            .region(region)
            .and_then(|r| r.definition().arena().map(|a| a.tuning().countdown_ticks()))
            .unwrap_or(0);
        let lasted = record.ended.get().saturating_sub(record.started.get());
        let fought = lasted >= u64::from(countdown) + MIN_LIVE_TICKS;
        if fought {
            for (side, members) in record.sides.iter().enumerate() {
                let rivals: Vec<i64> = record.sides[1 - side].iter().map(|c| wire(*c)).collect();
                let won = record.winner == Some(side as u8);
                for &character in members {
                    let fresh = self
                        .residents
                        .get_mut(&character)
                        .is_some_and(|r| r.arena.fresh_rivals(rivals.clone()));
                    if !fresh {
                        continue;
                    }
                    let kind = target(record.kind);
                    self.chronicles.emit_kind(
                        character,
                        QuestObjectiveKind::ArenaBout,
                        kind,
                        1,
                        Some(region),
                    );
                    if won {
                        self.chronicles.emit_kind(
                            character,
                            QuestObjectiveKind::ArenaWin,
                            kind,
                            1,
                            Some(region),
                        );
                    }
                }
            }
        }
        let Some(run) = self.world.region(region).map(|r| r.run().get()) else {
            return;
        };
        let settle = BoutSettle {
            region_id: i64::try_from(region.get()).unwrap_or(i64::MAX),
            run,
            bout: record.id,
            started_tick: record.started.get(),
            group: record.kind == BoutKind::Group,
            sides: [0, 1].map(|side| record.sides[side].iter().map(|c| wire(*c)).collect()),
            winner: record.winner,
            knockouts: record
                .knockouts
                .iter()
                .map(|k| (wire(k.character), k.by.map(wire)))
                .collect(),
            duration_ticks: lasted,
        };
        self.arena.queue.push_back((settle, 0));
    }

    /// One bout in flight at a time; a written bout moves the fighters' cached records.
    fn write_arena_bouts(&mut self) {
        if let Some((_, _, rx)) = self.arena.writing.as_mut() {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Ok(written)) => {
                    let (bout, _, _) = self.arena.writing.take().expect("polled above");
                    if written {
                        self.credit_arena_records(&bout);
                    }
                }
                Ok(Err(_)) | Err(TryRecvError::Closed) => {
                    let (bout, attempts, _) = self.arena.writing.take().expect("polled above");
                    if attempts + 1 < SETTLE_ATTEMPTS {
                        self.arena.queue.push_back((bout, attempts + 1));
                    }
                }
            }
        }
        let Some((bout, attempts)) = self.arena.queue.pop_front() else {
            return;
        };
        match self.db.try_arena_settle(bout.clone()) {
            Ok(rx) => self.arena.writing = Some((bout, attempts, rx)),
            Err(_) => self.arena.queue.push_front((bout, attempts)),
        }
    }

    /// Mirror a durable bout into the online fighters' cached records.
    fn credit_arena_records(&mut self, bout: &BoutSettle) {
        for (side, members) in bout.sides.iter().enumerate() {
            for &who in members {
                let Some(character) = u64::try_from(who).ok().and_then(CharacterId::new) else {
                    continue;
                };
                let Some(resident) = self.residents.get_mut(&character) else {
                    continue;
                };
                let record = &mut resident.arena.record;
                match bout.winner {
                    None => record.draws = record.draws.saturating_add(1),
                    Some(w) if usize::from(w) == side => {
                        record.wins = record.wins.saturating_add(1)
                    }
                    Some(_) => record.losses = record.losses.saturating_add(1),
                }
                let dealt = bout
                    .knockouts
                    .iter()
                    .filter(|(_, by)| *by == Some(who))
                    .count();
                record.knockouts = record
                    .knockouts
                    .saturating_add(u32::try_from(dealt).unwrap_or(u32::MAX));
                resident.arena.sent = None;
            }
        }
    }
}
