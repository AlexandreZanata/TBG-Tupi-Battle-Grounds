//! Brief centred notices under the target plate: heals, a fallen dinosaur, a change of
//! reputation, the illegal-attack warning and loot answers. Newest first, at most four.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::game::{hud::theme::PANEL_BG, i18n::UiFont};

const MAX_SHOWN: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Tone {
    Good,
    Warn,
    Bad,
}

impl Tone {
    fn color(self) -> Color {
        match self {
            Self::Good => Color::srgb(0.62, 0.88, 0.56),
            Self::Warn => Color::srgb(0.98, 0.78, 0.40),
            Self::Bad => Color::srgb(0.96, 0.50, 0.42),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Notice {
    text: String,
    tone: Tone,
    until: f32,
}

#[derive(Resource, Default)]
pub(in crate::game) struct Notices {
    shown: VecDeque<Notice>,
    dirty: bool,
}

impl Notices {
    /// Show `text` for `seconds` from `now` (presentation time).
    pub(in crate::game) fn push(&mut self, text: String, tone: Tone, now: f32, seconds: f32) {
        self.shown.retain(|n| n.text != text);
        self.shown.push_front(Notice {
            text,
            tone,
            until: now + seconds,
        });
        self.shown.truncate(MAX_SHOWN);
        self.dirty = true;
    }
}

#[derive(Component)]
pub(super) struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
        GlobalZIndex(36),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            top: px(92),
            left: percent(50),
            width: px(520),
            margin: UiRect::left(px(-260)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(5),
            ..default()
        },
    ));
}

pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    font: Res<UiFont>,
    mut notices: ResMut<Notices>,
    root: Single<Entity, With<Root>>,
) {
    let now = time.elapsed_secs();
    let before = notices.shown.len();
    notices.shown.retain(|n| n.until > now);
    if notices.shown.len() == before && !notices.dirty {
        return;
    }
    notices.dirty = false;
    commands.entity(*root).despawn_related::<Children>();
    for notice in &notices.shown {
        let chip = commands
            .spawn((
                ChildOf(*root),
                Node {
                    padding: UiRect::axes(px(14), px(6)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(5)),
                    max_width: percent(100),
                    ..default()
                },
                BackgroundColor(PANEL_BG),
                BorderColor::all(notice.tone.color().with_alpha(0.7)),
            ))
            .id();
        commands.spawn((
            ChildOf(chip),
            Text::new(notice.text.clone()),
            crate::game::i18n::ui_text_font(&font, 14.),
            TextColor(notice.tone.color()),
            TextLayout::justify(Justify::Center),
        ));
    }
}
