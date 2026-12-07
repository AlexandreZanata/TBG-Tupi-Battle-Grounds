//! Turn what changed between two life views into brief notices: a heal (`+45`), a dinosaur
//! that fell or stood up, a change of reputation, plus the illegal-attack warning and the
//! answers to loot claims. Only the authority's views drive them, never a local guess.

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_core::Reputation;
use tbg_world_protocol::{LifeResult, LifeView};

use super::{
    lane::{Answer, LifeLane, Origin},
    notices::{Notices, Tone},
    standing, text,
    warning::AttackGate,
};
use crate::game::{
    GameCatalog, GameFrame, hunter_bag::tr, i18n::Locale, mount_gear::text::coat,
    settings::SettingsState,
};

#[derive(Default)]
pub(super) struct Seen {
    view: Option<Arc<LifeView>>,
    warnings: u64,
    answers: u64,
}

/// What changed from `before` to `after`, as notice lines.
pub(super) fn changes(
    l: Locale,
    game: &GameCatalog,
    before: &LifeView,
    after: &LifeView,
) -> Vec<(String, Tone)> {
    let mut out = Vec::new();
    let applied = after.result == LifeResult::Applied;
    if applied && after.life == before.life && after.human_hp > before.human_hp {
        let gain = after.human_hp - before.human_hp;
        out.push((
            format!("+{gain}  {}", tr(l, "Explorador", "Explorer")),
            Tone::Good,
        ));
    }
    for mount in &after.mounts {
        let Some(old) = before.mounts.iter().find(|m| m.instance == mount.instance) else {
            continue;
        };
        let name = coat(l, game, mount.mount_ref);
        if mount.incapacitated && !old.incapacitated {
            let fell = tr(l, "Sua montaria caiu!", "Your mount fell!");
            out.push((format!("{fell}  ·  {name}"), Tone::Bad));
        } else if old.incapacitated && !mount.incapacitated {
            let up = tr(l, "de pé", "back on its feet");
            out.push((format!("{name} {up}  (+{})", mount.hp), Tone::Good));
        } else if applied && mount.hp > old.hp {
            out.push((format!("+{}  {name}", mount.hp - old.hp), Tone::Good));
        }
    }
    if after.record.reputation != before.record.reputation {
        let rep = standing::reputation(after.record.reputation);
        let (line, tone) = match rep {
            Reputation::Citizen => (tr(l, "Você voltou a ser", "You are again a"), Tone::Good),
            Reputation::Vigilante => (tr(l, "Você agora é", "You are now a"), Tone::Good),
            Reputation::Outsider => (tr(l, "Você agora é", "You are now an"), Tone::Warn),
            Reputation::Fugitive => (tr(l, "Você agora é", "You are now a"), Tone::Bad),
            Reputation::Bandit => (tr(l, "Você agora é", "You are now a"), Tone::Bad),
        };
        let name = text::standing(l, rep, after.record.notoriety);
        out.push((format!("{line} {name}"), tone));
    }
    out
}

fn loot_line(l: Locale, answer: Answer) -> (&'static str, Tone) {
    match answer {
        Answer::Life(LifeResult::Applied) => {
            (tr(l, "Saque coletado!", "Loot collected!"), Tone::Good)
        }
        Answer::Life(result) => text::answer(l, result)
            .map_or((text::refusal(l, None), Tone::Bad), |(line, _)| {
                (line, Tone::Bad)
            }),
        Answer::Refused(code) => (text::refusal(l, code), Tone::Bad),
    }
}

pub(super) fn update(
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    settings: Res<SettingsState>,
    gate: Res<AttackGate>,
    lane: Res<LifeLane>,
    time: Res<Time>,
    mut notices: ResMut<Notices>,
    mut seen: Local<Seen>,
) {
    let l = settings.active_locale();
    let now = time.elapsed_secs();
    if frame.life.is_none() {
        // A new connection starts from its first view, not from the last session's.
        seen.view = None;
    }
    if let Some(view) = frame.life.as_ref()
        && seen.view.as_ref().is_none_or(|old| !Arc::ptr_eq(old, view))
    {
        if let Some(old) = seen.view.as_deref() {
            for (line, tone) in changes(l, &game, old, view) {
                notices.push(line, tone, now, 3.5);
            }
        }
        seen.view = Some(view.clone());
    }
    if gate.warnings != seen.warnings {
        seen.warnings = gate.warnings;
        let warning = tr(
            l,
            "Atacar um cidadão tornará você Forasteiro. Ataque de novo para confirmar.",
            "Attacking a citizen will make you an Outsider. Attack again to confirm.",
        );
        notices.push(warning.to_owned(), Tone::Warn, now, 3.);
    }
    if lane.serial != seen.answers {
        seen.answers = lane.serial;
        if let Some(answer) = lane.answer_for(Origin::Loot) {
            let (line, tone) = loot_line(l, answer);
            notices.push(line.to_owned(), tone, now, 3.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::{MountLife, Record};

    fn view(result: LifeResult, human: u16, mount: (u16, bool), reputation: u8) -> LifeView {
        LifeView {
            epoch: 1,
            revision: 2,
            result,
            human_hp: human,
            human_max: 120,
            life: 1,
            active_mount: 9,
            mounts: vec![MountLife {
                instance: 9,
                mount_ref: 1,
                hp: mount.0,
                max_hp: 300,
                incapacitated: mount.1,
                recover_in_s: 0,
            }],
            human_ready_s: 0,
            mount_ready_s: 0,
            protected_s: 0,
            record: Record {
                reputation,
                ..Record::default()
            },
            loot: Vec::new(),
            death: None,
        }
    }

    #[test]
    fn adr0041_heals_falls_and_reputation_become_notices() {
        let game = GameCatalog(Arc::new(crate::game::sync::tests::fixture_catalog()));
        let l = Locale::PtBr;
        let before = view(LifeResult::Ready, 60, (200, false), 0);
        let healed = view(LifeResult::Applied, 105, (200, false), 0);
        let lines = changes(l, &game, &before, &healed);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].0.starts_with("+45"), "{}", lines[0].0);
        // A blow is no heal, a push is no heal (wire 1.31: 2 = Outsider).
        let hurt = view(
            LifeResult::Ready,
            70,
            (0, true),
            Reputation::Outsider.wire_code(),
        );
        let lines = changes(l, &game, &before, &hurt);
        assert!(lines[0].0.starts_with("Sua montaria caiu!"));
        assert_eq!(lines[1], ("Você agora é Forasteiro".to_owned(), Tone::Warn));
        assert_eq!(lines.len(), 2);
    }
}
