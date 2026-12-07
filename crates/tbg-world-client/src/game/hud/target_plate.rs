//! Top-center target & explorer-follow nameplate with species emblem and live distance (`m`).

use bevy::{ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::crest::{AlertBanner, ControlsHelpText, HpFill, HpText, TokensLabel, UnitLabel};
use super::theme::{HP_BG, PANEL_BG, TEXT_GOLD, TEXT_IVORY, display_name};
use crate::frontier_ui::{self, DANGER, DEEP, HEALTH};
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
pub(super) struct TargetEmblem;

#[derive(Component)]
pub(super) struct TargetEmblemFrame;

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

#[derive(Resource)]
pub(super) struct TargetEmblems {
    claw: Handle<Image>,
    bandit: Handle<Image>,
    peer: Handle<Image>,
    species: Vec<(&'static str, Handle<Image>)>,
}

impl TargetEmblems {
    fn for_species(&self, key: &str, catalog: &GameCatalog, assets: &AssetServer) -> Handle<Image> {
        if let Some(found) = self.species.iter().find(|(k, _)| *k == key) {
            return found.1.clone();
        }
        if let Some(path) = crate::game::autofarm::species_icon_path(key) {
            return assets.load(path);
        }
        let _ = catalog;
        self.claw.clone()
    }
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct TargetNodes<'w, 's> {
    crown: Single<'w, 's, &'static mut Visibility, With<EliteCrown>>,
    emblem: Single<'w, 's, &'static mut ImageNode, With<TargetEmblem>>,
    emblem_frame:
        Single<'w, 's, &'static mut BorderColor, (With<TargetEmblemFrame>, Without<TargetPlate>)>,
    plate: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BorderColor),
        (
            With<TargetPlate>,
            Without<TargetEmblemFrame>,
            Without<HpFill>,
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
            Without<HpText>,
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
            Without<HpText>,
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
            Without<HpText>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<HpFill>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
        ),
    >,
    emblems: Res<'w, TargetEmblems>,
    assets: Res<'w, AssetServer>,
}

pub(super) fn spawn_target_plate(commands: &mut Commands, assets: &AssetServer) {
    commands.insert_resource(TargetEmblems {
        claw: assets.load("ui/icons/dino_claw.png"),
        bandit: assets.load("ui/field-kit/predator_tooth.png"),
        peer: assets.load("ui/field-kit/crest.png"),
        species: Vec::new(),
    });

    let target_plate = commands
        .spawn((
            TargetPlate,
            crate::game::hud::viewport::HudDock::ModalTop,
            RelativeCursorPosition::default(),
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                left: percent(50),
                margin: UiRect::left(px(-168)),
                width: px(336),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(10),
                padding: UiRect::axes(px(10), px(7)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(CREATURE_BORDER),
        ))
        .id();

    let emblem_frame = commands
        .spawn((
            TargetEmblemFrame,
            Node {
                width: px(40),
                height: px(40),
                flex_shrink: 0.,
                padding: UiRect::all(px(3)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.2)),
                border_radius: frontier_ui::small_radius(),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(DEEP),
            BorderColor::all(CREATURE_BORDER),
            ChildOf(target_plate),
        ))
        .id();
    commands.spawn((
        TargetEmblem,
        ImageNode::new(assets.load("ui/icons/dino_claw.png")),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(emblem_frame),
    ));

    let body = commands
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                ..default()
            },
            ChildOf(target_plate),
        ))
        .id();

    let head = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(6),
                ..default()
            },
            ChildOf(body),
        ))
        .id();

    let title_clip = commands
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(head),
        ))
        .id();
    commands.spawn((
        TargetNameLabel,
        Text::new("Target"),
        TextFont::from_font_size(17.5).with_font(frontier_ui::title_font(assets)),
        TextColor(TEXT_IVORY),
        TextLayout::default().with_no_wrap(),
        ChildOf(title_clip),
    ));

    let crown = commands
        .spawn((
            EliteCrown,
            Visibility::Hidden,
            Node {
                width: px(15),
                height: px(9),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(head),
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
            BackgroundColor(TEXT_GOLD),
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
        BackgroundColor(TEXT_GOLD),
        ChildOf(crown),
    ));

    let target_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(17),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HP_BG),
            ChildOf(body),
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
        TextFont::from_font_size(12.0),
        TextColor(Color::WHITE),
        TextShadow {
            offset: Vec2::splat(1.),
            color: DEEP,
        },
        ChildOf(target_track),
    ));
    commands.spawn((
        TargetSubLabel,
        Text::new(""),
        TextFont::from_font_size(11.5),
        TextColor(Color::srgb(0.84, 0.88, 0.90)),
        Node {
            display: Display::None,
            ..default()
        },
        ChildOf(body),
    ));
}

pub(super) fn update_target_plate(
    frame: &GameFrame,
    gameplay: &GameCatalog,
    orders: &Orders,
    locale: i18n::Locale,
    target_ui: &mut TargetNodes,
) {
    let local_pos = frame
        .entities
        .iter()
        .find(|e| e.local)
        .map(|e| Vec2::new(e.draw_x_cm, e.draw_z_cm) * 0.01);

    if let Some(target) = frame.target.and_then(|_| {
        frame
            .entities
            .iter()
            .find(|e| frame.target == Some((e.id, e.generation)))
    }) {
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
        let is_bandit_or_npc = id.is_some_and(|d| {
            matches!(d.kind, DefinitionKind::Mount | DefinitionKind::Rider)
                || d.key.contains("bandit")
        });
        let emblem = if is_bandit_or_npc {
            target_ui.emblems.bandit.clone()
        } else if let Some(d) = id {
            target_ui
                .emblems
                .for_species(d.key, gameplay, &target_ui.assets)
        } else {
            target_ui.emblems.claw.clone()
        };
        if target_ui.emblem.image != emblem {
            target_ui.emblem.image = emblem;
        }
        let name = frame.public_identity(target).map_or_else(
            || {
                id.map_or_else(
                    || i18n::tr(locale, TextKey::TargetFallback).to_owned(),
                    |id| display_name(locale, id.key),
                )
            },
            |identity| identity.display_name.clone(),
        );
        let name = with_level(locale, name, target.level);
        if target_ui.name.0 != name {
            target_ui.name.0 = name;
        }
        let ratio = if target.max_hp > 0 {
            (target.hp as f32 / target.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let w = percent(ratio * 100.0);
        if target_ui.hp_fill.0.width != w {
            target_ui.hp_fill.0.width = w;
        }
        target_ui.hp_fill.1.set_if_neq(BackgroundColor(if elite {
            Color::srgb(0.66, 0.16, 0.24)
        } else {
            CREATURE_FILL
        }));
        let rim = if elite { TEXT_GOLD } else { CREATURE_BORDER };
        target_ui.plate.1.set_if_neq(BorderColor::all(rim));
        target_ui.emblem_frame.set_if_neq(BorderColor::all(rim));

        let hp_str = format!("{} / {}", target.hp, target.max_hp);
        if target_ui.hp_text.0 != hp_str {
            target_ui.hp_text.0 = hp_str;
        }

        let target_pos = Vec2::new(target.draw_x_cm, target.draw_z_cm) * 0.01;
        let dist_m = local_pos.map(|p| p.distance(target_pos).round() as u32);
        let pt = locale == i18n::Locale::PtBr;
        let mut parts: Vec<String> = Vec::with_capacity(3);
        parts.push(
            if is_bandit_or_npc {
                if pt { "Hostil" } else { "Hostile" }
            } else if elite {
                "Alpha / Elite"
            } else if pt {
                "Selvagem"
            } else {
                "Wild"
            }
            .to_owned(),
        );
        if let Some(m) = dist_m {
            parts.push(format!("{m}m"));
        }
        if let Some(kg) = body_weight::row_kg(&gameplay.0, target.content_ref, target.life) {
            parts.push(body_weight::labelled(locale, kg));
        }
        show_sub_label(target_ui, Some(parts.join("  ·  ")));
        if target_ui.plate.0.display != Display::Flex {
            target_ui.plate.0.display = Display::Flex;
        }
        return;
    }

    if let Order::Follow(key) = orders.order
        && let Some(peer) = frame
            .entities
            .iter()
            .find(|e| !e.local && e.life != EntityLife::Defeated && (e.id, e.generation) == key)
    {
        **target_ui.crown = Visibility::Hidden;
        if target_ui.emblem.image != target_ui.emblems.peer {
            target_ui.emblem.image = target_ui.emblems.peer.clone();
        }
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
        let w = percent(ratio * 100.0);
        if target_ui.hp_fill.0.width != w {
            target_ui.hp_fill.0.width = w;
        }
        target_ui.hp_fill.1.set_if_neq(BackgroundColor(PEER_FILL));
        target_ui.plate.1.set_if_neq(BorderColor::all(PEER_BORDER));
        target_ui
            .emblem_frame
            .set_if_neq(BorderColor::all(PEER_BORDER));
        let hp_str = format!("{} / {}", peer.hp, peer.max_hp);
        if target_ui.hp_text.0 != hp_str {
            target_ui.hp_text.0 = hp_str;
        }
        let peer_pos = Vec2::new(peer.draw_x_cm, peer.draw_z_cm) * 0.01;
        let dist = local_pos.map_or(String::new(), |p| {
            format!("{}m · ", p.distance(peer_pos).round() as u32)
        });
        let weight = body_weight::row_kg(&gameplay.0, peer.content_ref, peer.life)
            .map_or_else(String::new, |kg| {
                format!(" · {}", body_weight::labelled(locale, kg))
            });
        let sub = format!(
            "{dist}{}{weight} · {}",
            i18n::weapon_name(locale, peer.weapon_id),
            i18n::tr(locale, TextKey::FollowingHint)
        );
        show_sub_label(target_ui, Some(sub));
        if target_ui.plate.0.display != Display::Flex {
            target_ui.plate.0.display = Display::Flex;
        }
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
