//! Chronicles intentions waiting to be sent (`ADR-0067` §6, W-01): the client names a quest, an NPC
//! or an interface acknowledgement and the server decides. One intent leaves per frame through the
//! shared session budget; an intent the session cannot take yet waits for the next frame.

use std::collections::VecDeque;

use bevy::prelude::*;
use tbg_world_protocol::ChronicleAction;

use super::{demo::Demo, state::Chronicles};
use crate::game::{GameCatalog, Link, Session, send};

/// Intents held at most; a burst beyond it drops the oldest.
const OUTBOX: usize = 12;

#[derive(Resource, Default)]
pub(in crate::game) struct ChronicleOutbox {
    queue: VecDeque<ChronicleAction>,
}

impl ChronicleOutbox {
    pub(in crate::game) fn push(&mut self, action: ChronicleAction) {
        if self.queue.contains(&action) {
            return;
        }
        if self.queue.len() == OUTBOX {
            self.queue.pop_front();
        }
        self.queue.push_back(action);
    }

    /// Ask for the whole journal (login, join, journal opened).
    pub(in crate::game) fn inspect(&mut self) {
        self.push(ChronicleAction::Inspect);
    }

    pub(in crate::game) fn pending(&self) -> bool {
        !self.queue.is_empty()
    }
}

pub(super) fn has_work(outbox: Res<ChronicleOutbox>) -> bool {
    outbox.pending()
}

/// The revision an intent carries: mutating intents name the journal revision they saw.
fn revision_for(action: &ChronicleAction, journal: &Chronicles) -> u64 {
    match action {
        ChronicleAction::Inspect => 0,
        _ => journal.revision,
    }
}

pub(super) fn flush(
    mut outbox: ResMut<ChronicleOutbox>,
    journal: Res<Chronicles>,
    game: Res<GameCatalog>,
    demo: Option<ResMut<Demo>>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let Some(action) = outbox.queue.front().cloned() else {
        return;
    };
    if let Some(mut demo) = demo {
        // The capture fixture plays the authority; nothing reaches the server.
        outbox.queue.pop_front();
        demo.react(&action, &journal);
        return;
    }
    let Some(conn) = link.0.as_mut() else {
        return;
    };
    let now = session.clock.elapsed();
    let revision = revision_for(&action, &journal);
    if let Some(message) = session.sync.prepare_chronicles(revision, action, now) {
        send(&mut session.sync, &game.0, conn, &message, now);
        outbox.queue.pop_front();
    }
}
