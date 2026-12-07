//! Notice toasts and audio cues (`ADR-0067` §6–§7): each one-shot notice the server pushed becomes
//! a short bilingual toast under the top of the screen and, for accept / progress / ready / claim,
//! one of the existing interface sounds. The system runs only while notices or toasts exist.

use std::collections::VecDeque;

use bevy::prelude::*;
use tbg_world_protocol::ChronicleNotice;

use crate::{
    frontier_ui as theme,
    game::{
        chronicles::{
            catalog::{self, catalog},
            npcs::NpcDirectory,
            state::Chronicles,
        },
        hunter_bag::tr,
        i18n::{self, Locale},
        settings::SettingsState,
    },
};

/// Seconds a toast stays.
const LIFETIME_S: f32 = 4.5;
/// Toasts on screen at most; the oldest leaves first.
const SHOWN: usize = 3;

/// Interface sounds the audio driver plays on its next frame.
#[derive(Resource, Default)]
pub(in crate::game) struct ChronicleCues {
    queue: VecDeque<&'static str>,
}

impl ChronicleCues {
    pub(in crate::game) fn drain(&mut self) -> impl Iterator<Item = &'static str> + '_ {
        self.queue.drain(..)
    }
}

#[derive(Component)]
pub(in crate::game) struct ToastRoot;

#[derive(Component)]
pub(in crate::game) struct Toast {
    until: f32,
}

pub(in crate::game) fn setup(mut commands: Commands) {
    commands.init_resource::<ChronicleCues>();
    commands.spawn((
        ToastRoot,
        crate::game::map::GameplayHud,
        GlobalZIndex(30),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            top: vh(13.),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
            ..default()
        },
    ));
}

/// The existing interface sound of a notice kind (no new audio files).
pub(in crate::game) fn cue(kind: u8) -> Option<&'static str> {
    match kind {
        1 => Some("bag_open"),
        2 => Some("loot"),
        3 | 4 => Some("xp"),
        5 => Some("evolve"),
        _ => None,
    }
}

/// The toast line of a notice and whether it celebrates.
pub(in crate::game) fn line(
    l: Locale,
    notice: &ChronicleNotice,
    npcs: &NpcDirectory,
) -> (String, bool) {
    let quest = catalog().quest(&notice.quest);
    let title = quest.map_or(notice.quest.as_str(), |q| catalog::tr(l, &q.title));
    match notice.kind {
        1 => (
            format!("{}: {title}", tr(l, "Missão aceita", "Quest accepted")),
            false,
        ),
        2 => (
            format!("{}: {title}", tr(l, "Progresso", "Progress")),
            false,
        ),
        3 => (
            format!("{}: {title}", tr(l, "Etapa concluída", "Step completed")),
            false,
        ),
        4 => (
            format!(
                "{}: {title}",
                tr(l, "Pronta para concluir", "Ready to complete")
            ),
            true,
        ),
        5 if notice.data > 0 => (
            format!(
                "{}: {title}  +{} TC",
                tr(l, "Missão concluída", "Quest completed"),
                notice.data
            ),
            true,
        ),
        5 => (
            format!("{}: {title}", tr(l, "Missão concluída", "Quest completed")),
            true,
        ),
        6 => (
            format!("{}: {title}", tr(l, "Missão abandonada", "Quest abandoned")),
            false,
        ),
        7 => (
            format!(
                "{}: {title}",
                tr(l, "Contrato expirado", "Contract expired")
            ),
            false,
        ),
        8 => {
            let who = quest
                .and_then(|q| q.giver.as_deref())
                .and_then(|id| npcs.get(id))
                .map_or_else(String::new, |n| format!(" · {}", n.name));
            (
                format!(
                    "{} {}%{who}",
                    tr(l, "Confiança agora em", "Trust now at"),
                    notice.data
                ),
                true,
            )
        }
        _ => (title.to_owned(), false),
    }
}

pub(in crate::game) fn needed(journal: Res<Chronicles>, toasts: Query<(), With<Toast>>) -> bool {
    !journal.pending.is_empty() || !toasts.is_empty()
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<SettingsState>,
    font: Res<i18n::UiFont>,
    npcs: Res<NpcDirectory>,
    mut journal: ResMut<Chronicles>,
    mut cues: ResMut<ChronicleCues>,
    root: Single<Entity, With<ToastRoot>>,
    toasts: Query<(Entity, &Toast)>,
) {
    let now = time.elapsed_secs();
    let mut live: Vec<(Entity, f32)> = toasts.iter().map(|(e, t)| (e, t.until)).collect();
    for (entity, until) in &live {
        if *until <= now {
            commands.entity(*entity).despawn();
        }
    }
    live.retain(|(_, until)| *until > now);
    if journal.pending.is_empty() {
        return;
    }
    let l = settings.active_locale();
    let fresh: Vec<ChronicleNotice> = journal.pending.drain(..).collect();
    for notice in fresh {
        if let Some(sound) = cue(notice.kind)
            && !cues.queue.contains(&sound)
        {
            cues.queue.push_back(sound);
        }
        let (text, celebrate) = line(l, &notice, &npcs);
        if live.len() >= SHOWN {
            let (oldest, _) = live.remove(0);
            commands.entity(oldest).despawn();
        }
        let toast = commands
            .spawn((
                Toast {
                    until: now + LIFETIME_S,
                },
                Node {
                    padding: UiRect::axes(px(18), px(8)),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(theme::SURFACE.with_alpha(0.9)),
                BorderColor::all(if celebrate {
                    theme::GOLD
                } else {
                    theme::BRONZE
                }),
                ChildOf(*root),
            ))
            .id();
        commands.spawn((
            Text::new(text),
            i18n::ui_text_font(&font, 15.),
            TextColor(if celebrate {
                theme::GOLD_BRIGHT
            } else {
                theme::IVORY
            }),
            ChildOf(toast),
        ));
        live.push((toast, now + LIFETIME_S));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0067 §7: accept, progress, ready and claim reuse existing interface sounds.
    #[test]
    fn adr0067_notice_kinds_map_to_existing_ui_sounds() {
        assert_eq!(cue(1), Some("bag_open"));
        assert_eq!(cue(2), Some("loot"));
        assert_eq!(cue(4), Some("xp"));
        assert_eq!(cue(5), Some("evolve"));
        assert_eq!(cue(6), None);
        let npcs = NpcDirectory::default();
        let notice = ChronicleNotice {
            seq: 1,
            kind: 5,
            quest: "ch01_q01_welcome".into(),
            data: 25,
        };
        let (text, celebrate) = line(Locale::EnUs, &notice, &npcs);
        assert!(text.ends_with("+25 TC") && celebrate, "{text}");
    }
}
