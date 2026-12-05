//! Persistent graphics profile (Low, Medium, High, Ultra) and its bilingual selector (ENV16).
//!
//! The profile changes presentation only: vegetation range and density, wind, sky clouds,
//! ambient wildlife caps and the render budget (`graphics`). Navigation, collision, combat and
//! every authoritative entity are identical on every profile. Until the player picks one, the
//! profile follows the hardware (`hardware`, `calibrate`).

use super::SettingsState;
use crate::game::{
    hud::{selector::Choice, theme},
    i18n::{Locale, UiFont, ui_text_font},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Deserialize, Serialize)]
pub enum Detail {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl Detail {
    pub(in crate::game) fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    fn name(self, language: Locale) -> &'static str {
        match (language, self) {
            (Locale::PtBr, Self::Low) => "Baixo",
            (Locale::PtBr, Self::Medium) => "Médio",
            (Locale::PtBr, Self::High) => "Alto",
            (Locale::EnUs, Self::Low) => "Low",
            (Locale::EnUs, Self::Medium) => "Medium",
            (Locale::EnUs, Self::High) => "High",
            (_, Self::Ultra) => "Ultra",
        }
    }
}

fn caption(settings: &SettingsState) -> String {
    let language = settings.active_locale();
    let label = match language {
        Locale::PtBr => "Gráficos",
        Locale::EnUs => "Graphics",
    };
    let name = settings.detail.name(language);
    if settings.follows_hardware() {
        format!("{label}   ·   Auto ({name})")
    } else {
        format!("{label}   ·   {name}")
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
                Text::new(caption(settings)),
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
        settings.cycle_detail();
        super::storage::save(&settings);
    }
    let caption = caption(&settings);
    if text.0 != caption {
        text.0 = caption;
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
        // Walk-through cover is every short-range prop without a shadow: grass, flowers,
        // ferns, reeds, lily pads and the micro-habitat ground plants.
        let cover = !p.presentation.shadows;
        match detail {
            Detail::Ultra => *range *= 1.28,
            Detail::High => (),
            Detail::Medium | Detail::Low => {
                let low = detail == Detail::Low;
                *range *= if low { 0.55 } else { 0.72 };
                if cover {
                    let at = p.transform.translation;
                    let hash =
                        at.x.to_bits().wrapping_mul(0x9e3779b9) ^ at.z.to_bits().rotate_left(11);
                    // Medium keeps three quarters of the walk-through cover, Low half.
                    return hash % 4 >= if low { 2 } else { 1 };
                }
            }
        }
        true
    });
}
