//! Persistent graphics profile and its directly selectable cards: Automatic, which follows the
//! hardware (`hardware`, `calibrate`), and the four profiles (ENV16).

use super::{
    SettingsState,
    copy::{self, Label},
    view,
};
use crate::{
    frontier_ui as ui,
    game::{hud::selector::Choice, i18n::UiFont},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Deserialize, Serialize)]
pub enum Detail {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

const PROFILES: [Detail; 4] = [Detail::Low, Detail::Medium, Detail::High, Detail::Ultra];

pub(super) fn cards(
    parent: &mut ChildSpawnerCommands,
    font: &UiFont,
    title: &Handle<Font>,
    settings: &SettingsState,
) {
    let locale = settings.active_locale();
    let auto = settings.follows_hardware();
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(8),
            row_gap: px(8),
            ..default()
        })
        .with_children(|row| {
            // Automatic shows the level the hardware chose (ADR-0044 graphics profiles).
            let level = settings.recommended_detail as usize;
            let auto_card = Card {
                choice: Choice::DetailAuto,
                level,
                active: auto,
                name: Label::ProfileAuto,
                summary: Label::ProfileAutoSummary,
            };
            card(row, auto_card, locale, font, title);
            for (index, detail) in PROFILES.into_iter().enumerate() {
                let profile = Card {
                    choice: Choice::Detail(detail),
                    level: index,
                    active: !auto && settings.detail == detail,
                    name: Label::Profile(detail),
                    summary: Label::ProfileSummary(detail),
                };
                card(row, profile, locale, font, title);
            }
        });
}

/// One selectable graphics card: level bars, a selection mark, a name and a summary.
struct Card {
    choice: Choice,
    level: usize,
    active: bool,
    name: Label,
    summary: Label,
}

fn card(
    row: &mut ChildSpawnerCommands,
    card: Card,
    locale: crate::game::i18n::Locale,
    font: &UiFont,
    title: &Handle<Font>,
) {
    row.spawn(view::button(
        card.choice,
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::FlexStart,
            flex_grow: 1.,
            flex_basis: px(124),
            min_width: px(112),
            min_height: px(165),
            row_gap: px(8),
            padding: UiRect::all(px(9)),
            ..view::button_node()
        },
    ))
    .with_children(|spawned| {
        profile_mark(spawned, card.level, card.choice, card.active, font);
        copy::text(
            spawned,
            locale,
            card.name,
            TextFont::from_font_size(21.).with_font(title.clone()),
            ui::IVORY,
        );
        let summary = copy::ui_label(spawned, locale, card.summary, font, 13., ui::SECONDARY);
        spawned
            .commands()
            .entity(summary)
            .insert(TextLayout::justify(Justify::Center));
    });
}

fn profile_mark(
    parent: &mut ChildSpawnerCommands,
    index: usize,
    choice: Choice,
    active: bool,
    font: &UiFont,
) {
    parent
        .spawn(Node {
            width: percent(100),
            height: px(26),
            align_items: AlignItems::FlexEnd,
            justify_content: JustifyContent::Center,
            column_gap: px(4),
            ..default()
        })
        .with_children(|bars| {
            for level in 0..4 {
                bars.spawn((
                    Node {
                        width: px(7),
                        height: px(7. + level as f32 * 4.),
                        border_radius: BorderRadius::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(if level <= index { ui::GOLD } else { ui::BORDER }),
                ));
            }
        });
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: px(4),
            right: px(3),
            ..default()
        })
        .with_children(|mark| view::mark(mark, choice, active, "●", font));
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
