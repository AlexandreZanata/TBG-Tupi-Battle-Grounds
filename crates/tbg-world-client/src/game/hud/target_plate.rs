//! Top-center target & explorer-follow nameplate and live HP bar.

use bevy::{ecs::system::SystemParam, prelude::*};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::crest::{
    AlertBanner, CompassLabel, ControlsHelpText, CooldownFill, HpFill, HpText, TokensLabel,
    UnitLabel, WeaponNameLabel,
};
use super::theme::{HP_BG, PANEL_BG, TEXT_IVORY, display_name};
use crate::frontier_ui::{self, DANGER, HEALTH};
use crate::game::{
    GameCatalog, GameFrame, body_weight,
    i18n::{self, TextKey},
    orders::{Order, Orders},
};

const CREATURE_BORDER: Color = DANGER;
const CREATURE_FILL: Color = HEALTH;
const PEER_BORDER: Color = Color::srgb(0.24, 0.68, 0.96);
const PEER_FILL: Color = Color::srgb(0.18, 0.56, 0.96);

#[derive(Component)]
pub(super) struct TargetPlate;

#[derive(Component)]
pub(super) struct EliteCrown;
#[derive(Component)]
pub(super) struct TargetNameLabel;

#[derive(Component)]
pub(super) struct TargetHpFill;

#[derive(Component)]
pub(super) struct TargetHpText;

#[derive(Component)]
pub(super) struct TargetSubLabel;

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct TargetNodes<'w, 's> {
    crown: Single<'w, 's, &'static mut Visibility, With<EliteCrown>>,
    plate: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BorderColor),
        (
            With<TargetPlate>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetHpFill>,
            Without<TargetSubLabel>,
        ),
    >,
    name: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TargetNameLabel>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    hp_fill: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<TargetHpFill>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
            Without<TargetSubLabel>,
        ),
    >,
    hp_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TargetHpText>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    sub_label: Single<
        'w,
        's,
        (&'static mut Text, &'static mut Node),
        (
            With<TargetSubLabel>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
        ),
    >,
}

pub(super) fn spawn_target_plate(commands: &mut Commands, assets: &AssetServer) {
    let target_plate = commands
        .spawn((
            TargetPlate,
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                left: percent(50),
                margin: UiRect::left(px(-132)),
                width: px(264),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1.5)),
                border_radius: frontier_ui::radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(CREATURE_BORDER),
        ))
        .id();

    let crown = commands
        .spawn((
            EliteCrown,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                right: px(12),
                width: px(15),
                height: px(9),
                ..default()
            },
            ChildOf(target_plate),
        ))
        .id();
    for (x, y, height, rotation) in [(0., 1., 6., -22.), (6., 0., 8., 0.), (12., 1., 6., 22.)] {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y),
                width: px(3.),
                height: px(height),
                ..default()
            },
            UiTransform::from_rotation(Rot2::degrees(rotation)),
            BackgroundColor(super::theme::TEXT_GOLD),
            ChildOf(crown),
        ));
    }
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: px(0),
            width: px(15),
            height: px(3),
            ..default()
        },
        BackgroundColor(super::theme::TEXT_GOLD),
        ChildOf(crown),
    ));
    commands.spawn((
        TargetNameLabel,
        Text::new("Target"),
        TextFont::from_font_size(19.).with_font(frontier_ui::title_font(assets)),
        TextColor(TEXT_IVORY),
        ChildOf(target_plate),
    ));

    let target_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(19),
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
        BackgroundColor(CREATURE_FILL),
        ChildOf(target_track),
    ));
    commands.spawn((
        TargetHpText,
        Text::new(""),
        TextFont::from_font_size(13.),
        TextColor(Color::WHITE),
        TextShadow {
            offset: Vec2::splat(1.),
            color: frontier_ui::DEEP,
        },
        ChildOf(target_track),
    ));
    commands.spawn((
        TargetSubLabel,
        Text::new(""),
        TextFont::from_font_size(13.),
        TextColor(Color::srgb(0.68, 0.88, 1.0)),
        Node {
            display: Display::None,
            ..default()
        },
        ChildOf(target_plate),
    ));
}

pub(super) fn update_target_plate(
    frame: &GameFrame,
    gameplay: &GameCatalog,
    orders: &Orders,
    locale: i18n::Locale,
    target_ui: &mut TargetNodes,
) {
    if let Some(target) = frame
        .entities
        .iter()
        .find(|e| frame.target == Some((e.id, e.generation)))
    {
        let id = gameplay.0.definition_id(target.content_ref);
        let elite =
            id.and_then(|id| gameplay.0.species(id.key))
                .is_some_and(|(region, species)| {
                    region
                        .species()
                        .iter()
                        .all(|regular| regular.key() != species.key())
                });
        **target_ui.crown = if elite {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let name = frame.public_identity(target).map_or_else(
            || {
                id.map_or_else(
                    || i18n::tr(locale, TextKey::TargetFallback).to_owned(),
                    |id| display_name(locale, id.key),
                )
            },
            |identity| identity.display_name.clone(),
        );
        // ADR-0035: every wild individual shows the level the authority gave it.
        let name = with_level(locale, name, target.level);
        if target_ui.name.0 != name {
            target_ui.name.0 = name;
        }
        let ratio = if target.max_hp > 0 {
            (target.hp as f32 / target.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        target_ui.hp_fill.0.width = percent(ratio * 100.0);
        target_ui.hp_fill.1.0 = if elite {
            Color::srgb(0.66, 0.16, 0.24)
        } else {
            CREATURE_FILL
        };
        *target_ui.plate.1 = BorderColor::all(if elite {
            super::theme::TEXT_GOLD
        } else {
            CREATURE_BORDER
        });
        let hp_str = format!("{} / {}", target.hp, target.max_hp);
        if target_ui.hp_text.0 != hp_str {
            target_ui.hp_text.0 = hp_str;
        }
        // ADR-0044: the mass the authority pushes with, the same for every individual of a form.
        let weight = body_weight::row_kg(&gameplay.0, target.content_ref, target.life)
            .map(|kg| body_weight::labelled(locale, kg));
        show_sub_label(target_ui, weight);
        target_ui.plate.0.display = Display::Flex;
        return;
    }

    if let Order::Follow(key) = orders.order
        && let Some(peer) = frame
            .entities
            .iter()
            .find(|e| !e.local && e.life != EntityLife::Defeated && (e.id, e.generation) == key)
    {
        **target_ui.crown = Visibility::Hidden;
        let mount_or_on_foot = gameplay.0.definition_id(peer.content_ref).map_or_else(
            || i18n::tr(locale, TextKey::TargetFallback).to_owned(),
            |id| match id.kind {
                DefinitionKind::Rider => i18n::tr(locale, TextKey::OnFootTag).to_owned(),
                _ => display_name(locale, id.key),
            },
        );
        let name = frame.public_identity(peer).map_or_else(
            || format!("{} #{}", i18n::tr(locale, TextKey::ExplorerPrefix), peer.id),
            |identity| identity.display_name.clone(),
        );
        let title = with_level(locale, format!("{name} · {mount_or_on_foot}"), peer.level);
        if target_ui.name.0 != title {
            target_ui.name.0 = title;
        }
        let ratio = if peer.max_hp > 0 {
            (peer.hp as f32 / peer.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        target_ui.hp_fill.0.width = percent(ratio * 100.0);
        target_ui.hp_fill.1.0 = PEER_FILL;
        *target_ui.plate.1 = BorderColor::all(PEER_BORDER);
        let hp_str = format!("{} / {}", peer.hp, peer.max_hp);
        if target_ui.hp_text.0 != hp_str {
            target_ui.hp_text.0 = hp_str;
        }
        let weight = body_weight::row_kg(&gameplay.0, peer.content_ref, peer.life)
            .map_or_else(String::new, |kg| {
                format!(" · {}", body_weight::labelled(locale, kg))
            });
        let sub = format!(
            "{}{weight}\n{}",
            i18n::weapon_name(locale, peer.weapon_id),
            i18n::tr(locale, TextKey::FollowingHint)
        );
        show_sub_label(target_ui, Some(sub));
        target_ui.plate.0.display = Display::Flex;
        return;
    }

    if target_ui.plate.0.display != Display::None {
        target_ui.plate.0.display = Display::None;
    }
}

/// Show `text` under the HP bar, or hide the line.
fn show_sub_label(target_ui: &mut TargetNodes, text: Option<String>) {
    let display = if text.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if let Some(text) = text
        && target_ui.sub_label.0.0 != text
    {
        target_ui.sub_label.0.0 = text;
    }
    if target_ui.sub_label.1.display != display {
        target_ui.sub_label.1.display = display;
    }
}

/// "Name · Nv. 7" / "Name · Lv. 7"; a row without a level keeps its plain name.
fn with_level(locale: crate::game::i18n::Locale, name: String, level: u16) -> String {
    if level == 0 {
        return name;
    }
    let tag = if locale == crate::game::i18n::Locale::PtBr {
        "Nv."
    } else {
        "Lv."
    };
    format!("{name} · {tag} {level}")
}
