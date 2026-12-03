//! The single lane of life requests. The authority serves one life request per explorer at a
//! time, so the recovery counter, the loot prompt and the wanted board share this lane: it
//! sends at the latest view's revision, remembers who asked, and settles the answer from the
//! life view's result or, when no view came back, from the receipt.

use std::{sync::Arc, time::Duration};

use bevy::prelude::*;
use tbg_world_protocol::{LifeAction, LifeResult, LifeView, ResultCode};

use crate::game::{GameCatalog, GameFrame, Link, Session, send};

/// A request with no receipt after this long is abandoned; the next press repeats it.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Origin {
    Recovery,
    Loot,
    Wanted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Answer {
    /// What the life view said about the request.
    Life(LifeResult),
    /// Refused without a view (busy, rate limited), or `None` when no receipt came back.
    Refused(Option<ResultCode>),
}

#[derive(Resource, Default)]
pub(in crate::game) struct LifeLane {
    pending: Option<(Origin, Duration)>,
    /// Who sent the latest request, kept after its receipt so a late view is still theirs.
    asked: Option<Origin>,
    /// Whether a life view already answered the latest request.
    viewed: bool,
    /// The latest answer and who it answers; `serial` grows with every new answer.
    pub answer: Option<(Origin, Answer)>,
    pub serial: u64,
    seen: Option<Arc<LifeView>>,
}

impl LifeLane {
    pub(in crate::game) fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub(in crate::game) fn pending(&self, origin: Origin) -> bool {
        self.pending.is_some_and(|(o, _)| o == origin)
    }

    /// The latest answer if it belongs to `origin`.
    pub(in crate::game) fn answer_for(&self, origin: Origin) -> Option<Answer> {
        self.answer.filter(|(o, _)| *o == origin).map(|(_, a)| a)
    }

    fn settle(&mut self, answer: Answer) {
        if let Some(origin) = self.asked {
            self.answer = Some((origin, answer));
            self.serial = self.serial.wrapping_add(1);
        }
    }

    /// A view carrying a request's result answers the latest request (unsolicited pushes read
    /// `Ready`); then the receipt ends the wait, and a refusal without a view is the answer.
    fn observe(
        &mut self,
        view: Option<&Arc<LifeView>>,
        receipt: Option<ResultCode>,
        now: Duration,
    ) {
        let changed = match (&self.seen, view) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        if changed {
            self.seen = view.cloned();
            if let Some(result) = view.map(|v| v.result).filter(|r| *r != LifeResult::Ready) {
                self.viewed = true;
                self.settle(Answer::Life(result));
            }
        }
        let Some((_, since)) = self.pending else {
            return;
        };
        if let Some(code) = receipt {
            self.pending = None;
            if code != ResultCode::Accepted && !self.viewed {
                self.settle(Answer::Refused(Some(code)));
            }
        } else if now.saturating_sub(since) > PATIENCE {
            self.pending = None;
            self.settle(Answer::Refused(None));
        }
    }
}

/// Send `action` on behalf of `origin`; state changes name the latest view's revision.
pub(in crate::game) fn request(
    lane: &mut LifeLane,
    (session, link, game): (&mut Session, &mut Link, &GameCatalog),
    frame: &GameFrame,
    origin: Origin,
    action: LifeAction,
) -> bool {
    if lane.busy() {
        return false;
    }
    let revision = match action {
        LifeAction::Inspect | LifeAction::Wanted { .. } => 0,
        _ => match frame.life.as_deref() {
            Some(view) => view.revision,
            None => return false,
        },
    };
    let now = session.clock.elapsed();
    let Some(message) = session.sync.prepare_life(revision, action, now) else {
        return false;
    };
    let Some(connection) = link.0.as_mut() else {
        return false;
    };
    send(&mut session.sync, &game.0, connection, &message, now);
    lane.pending = Some((origin, now));
    lane.asked = Some(origin);
    lane.viewed = false;
    true
}

pub(in crate::game) fn settle(
    frame: Res<GameFrame>,
    session: Res<Session>,
    mut lane: ResMut<LifeLane>,
) {
    let receipt = session.sync.life_receipt();
    lane.observe(frame.life.as_ref(), receipt, session.clock.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::Record;

    fn view(result: LifeResult) -> Arc<LifeView> {
        Arc::new(LifeView {
            epoch: 1,
            revision: 2,
            result,
            human_hp: 100,
            human_max: 120,
            life: 1,
            active_mount: 0,
            mounts: Vec::new(),
            human_ready_s: 0,
            mount_ready_s: 0,
            protected_s: 0,
            record: Record::default(),
            loot: Vec::new(),
            death: None,
        })
    }

    fn asked(origin: Origin) -> LifeLane {
        LifeLane {
            pending: Some((origin, Duration::ZERO)),
            asked: Some(origin),
            ..LifeLane::default()
        }
    }

    #[test]
    fn adr0041_the_view_result_answers_the_request_and_the_receipt_does_not_override_it() {
        let mut lane = asked(Origin::Recovery);
        let ms = Duration::from_millis;
        // An unsolicited push first: it answers nothing.
        lane.observe(Some(&view(LifeResult::Ready)), None, ms(10));
        assert!(lane.answer.is_none() && lane.busy());
        let answered = view(LifeResult::Cooldown);
        lane.observe(Some(&answered), None, ms(20));
        // The receipt follows the same view.
        lane.observe(Some(&answered), Some(ResultCode::RuleRejected), ms(30));
        assert!(!lane.busy());
        assert_eq!(
            lane.answer_for(Origin::Recovery),
            Some(Answer::Life(LifeResult::Cooldown))
        );
    }

    #[test]
    fn a_refusal_without_a_view_and_silence_are_answers_too() {
        let ms = Duration::from_millis;
        let mut busy = asked(Origin::Loot);
        busy.observe(None, Some(ResultCode::Busy), ms(5));
        assert_eq!(
            busy.answer_for(Origin::Loot),
            Some(Answer::Refused(Some(ResultCode::Busy)))
        );
        let mut silent = asked(Origin::Wanted);
        silent.observe(None, None, PATIENCE + ms(1));
        assert_eq!(
            silent.answer_for(Origin::Wanted),
            Some(Answer::Refused(None))
        );
        assert!(silent.answer_for(Origin::Loot).is_none());
    }
}
