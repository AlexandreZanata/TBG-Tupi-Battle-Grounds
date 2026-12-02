//! Persistent vegetation detail and its bilingual selector.

use super::SettingsState;
use crate::game::{
    hud::{selector::Choice, theme},
    i18n::{Locale, UiFont, ui_text_font},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Deserialize, Serialize)]
pub enum Detail {
    Medium,
    #[default]
    High,
    Ultra,
}

impl Detail {
    pub(in crate::game) fn next(self) -> Self {
        match self {
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Medium,
        }
    }

    fn caption(self, language: Locale) -> &'static str {
        match (language, self) {
            (Locale::PtBr, Self::Medium) => "Vegetação   ·   Média",
            (Locale::PtBr, Self::High) => "Vegetação   ·   Alta",
            (Locale::PtBr, Self::Ultra) => "Vegetação   ·   Ultra",
            (Locale::EnUs, Self::Medium) => "Vegetation   ·   Medium",
            (Locale::EnUs, Self::High) => "Vegetation   ·   High",
            (Locale::EnUs, Self::Ultra) => "Vegetation   ·   Ultra",
        }
    }
}

#[derive(Component)]
pub(in crate::game) struct DetailLabel;
#[derive(Component)]
pub(in crate::game) struct DetailButton;

pub(super) fn row(
    commands: &mut Commands,
    parent: Entity,
    font: &UiFont,
    settings: &SettingsState,
) {
    let controls = commands
        .spawn((
            Node {
                column_gap: px(8),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    super::super::camera_mode::button(commands, controls, font, settings);
    super::super::gateway::preference::button(commands, controls, font, settings);
    commands
        .spawn((
            DetailButton,
            Choice::Detail,
            RelativeCursorPosition::default(),
            Node {
                justify_content: JustifyContent::Center,
                padding: UiRect::axes(px(8), px(5)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(theme::CARD_BG),
            BorderColor::all(theme::PANEL_BORDER),
            ChildOf(controls),
        ))
        .with_children(|p| {
            p.spawn((
                DetailLabel,
                Text::new(settings.detail.caption(settings.active_locale())),
                ui_text_font(font, 11.5),
                TextColor(theme::TEXT_IVORY),
            ));
        });
}

pub(in crate::game) fn update(
    mouse: Res<ButtonInput<MouseButton>>,
    mut settings: ResMut<SettingsState>,
    button: Single<&RelativeCursorPosition, With<DetailButton>>,
    mut text: Single<&mut Text, With<DetailLabel>>,
) {
    if !settings.open {
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && button.cursor_over() {
        settings.detail = settings.detail.next();
        super::storage::save(&settings);
    }
    let caption = settings.detail.caption(settings.active_locale());
    if text.0 != caption {
        text.0 = caption.to_owned();
    }
}

/// Static range and density change once on region entry or a detail selection.
pub(in crate::game) fn dress(
    detail: Detail,
    placements: &mut Vec<crate::scenery::statics::Placement>,
) {
    placements.retain_mut(|p| {
        let Some(range) = &mut p.presentation.visible_until else {
            return true;
        };
        let cover = matches!(p.id.as_str(), "forest_grass_a" | "forest_flower_a");
        match detail {
            Detail::Ultra => *range *= 1.28,
            Detail::High => (),
            Detail::Medium => {
                *range *= 0.72;
                if cover {
                    let at = p.transform.translation;
                    let hash =
                        at.x.to_bits().wrapping_mul(0x9e3779b9) ^ at.z.to_bits().rotate_left(11);
                    return hash % 4 != 0;
                }
            }
        }
        true
    });
}
