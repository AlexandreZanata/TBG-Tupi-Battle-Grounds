//! Feed the journal from the session (`ADR-0067` §6): every Chronicles view in arrival order, the
//! full view request on login or join, the reset when a connection ends and the acknowledgement of
//! the notices queued for display. Idle frames return after a few comparisons.

use bevy::prelude::*;
use tbg_world_protocol::{ChronicleAction, ServerMsg};

use super::{clock::ServerClock, demo::Demo, outbox::ChronicleOutbox, state::Chronicles};
use crate::game::{ClientStatus, GameCatalog, GameFrame, Session};

#[allow(clippy::too_many_arguments)]
pub(super) fn ingest(
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut journal: ResMut<Chronicles>,
    mut outbox: ResMut<ChronicleOutbox>,
    mut clock: ResMut<ServerClock>,
    time: Res<Time<Real>>,
    demo: Option<ResMut<Demo>>,
    mut was_active: Local<bool>,
) {
    let active = frame.status == ClientStatus::Active;
    if matches!(
        frame.status,
        ClientStatus::Connecting | ClientStatus::Closed(_)
    ) && journal.bypass_change_detection().known
    {
        journal.reset();
    }
    if active && !*was_active {
        outbox.inspect();
    }
    *was_active = active;
    // The capture fixture stands in for the authority and enters its views through the very
    // path a server message takes, wallet balance included.
    if let Some(mut demo) = demo {
        // The fixture alone describes the journal: a server's own views are dropped unread.
        if session.bypass_change_detection().sync.has_chronicles() {
            session.sync.drain_chronicles().for_each(drop);
        }
        if !demo.has_views() {
            return;
        }
        let now = session.clock.elapsed();
        for view in demo.take_views() {
            let _ = session
                .sync
                .receive(&game.0, ServerMsg::Chronicles(view), now);
        }
    }
    if !session.bypass_change_detection().sync.has_chronicles() {
        return;
    }
    let journal = &mut *journal;
    let mut requery = false;
    for view in session.sync.drain_chronicles() {
        requery |= !view.full && !journal.known;
        clock.sync(view.periods.now_unix, &time);
        journal.apply(view);
    }
    if let Some(seq) = journal.ack_due.take() {
        outbox.push(ChronicleAction::Ack { seq });
    }
    if requery {
        outbox.inspect();
    }
}
