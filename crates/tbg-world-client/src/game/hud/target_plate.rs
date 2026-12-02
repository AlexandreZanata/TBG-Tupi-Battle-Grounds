//! Top-center target nameplate and live HP bar shown only while targeting.

use bevy::{ecs::system::SystemParam, prelude::*};

use super::crest::{
    AlertBanner, CompassLabel, CooldownFill, HpFill, HpText, RegionLabel, TokensLabel,
    WeaponNameLabel,
};
use super::theme::{HP_BG, PANEL_BG, TEXT_IVORY, display_name};
use crate::game::{GameCatalog, GameFrame, i18n};

#[derive(Component)]
pub(super) struct TargetPlate;

#[derive(Component)]
pub(super) struct TargetNameLabel;

#[derive(Component)]
pub(super) struct TargetHpFill;

#[derive(Component)]
pub(super) struct TargetHpText;

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct TargetNodes<'w, 's> {
    plate: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<TargetPlate>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetHpFill>,
        ),
    >,
    name: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TargetNameLabel>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetHpText>,
        ),
    >,
    hp_fill: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<TargetHpFill>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
        ),
    >,
    hp_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TargetHpText>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
        ),
    >,
}

pub(super) fn spawn_target_plate(commands: &mut Commands) {
    let target_plate = commands
        .spawn((
            TargetPlate,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                left: percent(50),
                margin: UiRect::left(px(-115)),
                width: px(230),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(Color::srgb(0.76, 0.34, 0.22)),
        ))
        .id();

    commands.spawn((
        TargetNameLabel,
        Text::new("Target"),
        TextFont::from_font_size(12.5),
        TextColor(TEXT_IVORY),
        ChildOf(target_plate),
    ));

    let target_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(14),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HP_BG),
            ChildOf(target_plate),
        ))
        .id();
    commands.spawn((
        TargetHpFill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb(0.86, 0.24, 0.18)),
        ChildOf(target_track),
    ));
    commands.spawn((
        TargetHpText,
        Text::new(""),
        TextFont::from_font_size(10.5),
        TextColor(Color::WHITE),
        ChildOf(target_track),
    ));
}

pub(super) fn update_target_plate(
    frame: &GameFrame,
    gameplay: &GameCatalog,
    locale: i18n::Locale,
    target_ui: &mut TargetNodes,
) {
    if let Some(target) = frame
        .entities
        .iter()
        .find(|e| frame.target == Some((e.id, e.generation)))
    {
        let name = gameplay.0.definition_id(target.content_ref).map_or_else(
            || i18n::tr(locale, i18n::TextKey::TargetFallback).to_owned(),
            |id| display_name(locale, id.key),
        );
        if target_ui.name.0 != name {
            target_ui.name.0 = name;
        }
        let ratio = if target.max_hp > 0 {
            (target.hp as f32 / target.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        target_ui.hp_fill.width = percent(ratio * 100.0);
        let hp_str = format!("{} / {}", target.hp, target.max_hp);
        if target_ui.hp_text.0 != hp_str {
            target_ui.hp_text.0 = hp_str;
        }
        target_ui.plate.display = Display::Flex;
    } else if target_ui.plate.display != Display::None {
        target_ui.plate.display = Display::None;
    }
}
