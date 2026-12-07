//! The explorer crest displays the accepted mount portrait, on-foot state and nearby count; the
//! explorer card shows the roster portrait, or the rendered one of a custom look.

use crate::frontier_ui;

use super::theme::{CARD_BG, PANEL_BORDER, TEXT_IVORY};
use crate::game::{
    GameCatalog, GameFrame,
    i18n::{self, TextKey},
    mount_profile::STABLE_MOUNTS,
    settings::SettingsState,
};
use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

#[derive(Component)]
pub(in crate::game) struct RosterLabel;

#[derive(Component)]
pub(in crate::game) struct CrestPortrait;
#[derive(Component)]
pub(in crate::game) struct FootCaption;
#[derive(Component)]
pub(in crate::game) struct NearbyBadge;

pub(super) fn portrait(commands: &mut Commands, row: Entity) {
    let frame = portrait_frame(commands, row, super::crest::CrestPart::MountPortrait);
    commands.spawn((
        CrestPortrait,
        ImageNode::default(),
        Node {
            width: percent(100),
            height: percent(100),
            display: Display::None,
            ..default()
        },
        ChildOf(frame),
    ));
    commands.spawn((
        FootCaption,
        Text::new(""),
        TextFont::from_font_size(12.5),
        TextColor(TEXT_IVORY),
        ChildOf(frame),
    ));
}

fn portrait_frame(commands: &mut Commands, row: Entity, part: super::crest::CrestPart) -> Entity {
    commands
        .spawn((
            part,
            Node {
                width: px(60),
                height: px(60),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.,
                border: UiRect::all(px(1.5)),
                border_radius: frontier_ui::small_radius(),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(PANEL_BORDER),
            BackgroundColor(CARD_BG),
            ChildOf(row),
        ))
        .id()
}

#[derive(Component)]
pub(in crate::game) struct ExplorerCard;

#[derive(Component)]
pub(in crate::game) struct ExplorerPortrait;

pub(super) fn explorer_portrait(commands: &mut Commands, row: Entity, assets: &AssetServer) {
    let frame = portrait_frame(commands, row, super::crest::CrestPart::ExplorerPortrait);
    let look = crate::game::roster::selected("");
    commands.spawn((
        ExplorerPortrait,
        ImageNode::new(assets.load(portrait_path(&look.id))),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(frame),
    ));
}

fn portrait_path(id: &str) -> String {
    format!("ui/roster/{id}_portrait.png")
}

pub(in crate::game) fn update_explorer_portrait(
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    assets: Res<AssetServer>,
    custom: Res<super::look_portrait::LookPortrait>,
    mut shown: Local<Option<&'static str>>,
    mut portrait: Single<&mut ImageNode, With<ExplorerPortrait>>,
    card: Single<&mut Node, With<ExplorerCard>>,
) {
    let display = if frame.life.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    card.into_inner()
        .map_unchanged(|node| &mut node.display)
        .set_if_neq(display);
    // A recipe has no roster portrait: show the rendered one (ADR-0047).
    if let Some(image) = custom.shown() {
        if portrait.image != *image {
            portrait.image = image.clone();
            *shown = None;
        }
        return;
    }
    let look = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map_or_else(
            || crate::game::roster::selected(&settings.appearance),
            |entity| crate::game::roster::visible(entity.appearance, true, &settings),
        );
    if *shown != Some(look.id.as_str()) {
        portrait.image = assets.load(portrait_path(&look.id));
        *shown = Some(look.id.as_str());
    }
}

pub(super) fn badge(commands: &mut Commands, row: Entity) {
    commands.spawn((
        NearbyBadge,
        Text::new(""),
        TextLayout::default().with_no_wrap(),
        TextFont::from_font_size(11.0),
        TextColor(frontier_ui::SUCCESS),
        ChildOf(row),
    ));
}

pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    assets: Res<AssetServer>,
    mut last_mount: Local<Option<&'static str>>,
    mut roster_label: Single<
        &mut Text,
        (
            With<RosterLabel>,
            Without<FootCaption>,
            Without<NearbyBadge>,
        ),
    >,
    mut portrait: Single<(&mut ImageNode, &mut Node), With<CrestPortrait>>,
    mut foot: Single<
        &mut Text,
        (
            With<FootCaption>,
            Without<NearbyBadge>,
            Without<RosterLabel>,
        ),
    >,
    mut badge: Single<
        &mut Text,
        (
            With<NearbyBadge>,
            Without<FootCaption>,
            Without<RosterLabel>,
        ),
    >,
) {
    let locale = settings.active_locale();
    let roster_name = i18n::tr(locale, TextKey::RosterButton);
    if roster_label.0 != roster_name {
        roster_label.0 = roster_name.to_owned();
    }
    let player = frame
        .entities
        .iter()
        .find(|e| e.local)
        .and_then(|e| catalog.0.definition_id(e.content_ref));
    let mount = player
        .filter(|p| p.kind == DefinitionKind::Mount)
        .and_then(|p| {
            STABLE_MOUNTS
                .iter()
                .find(|m| m.catalog_key == p.key)
                .or_else(|| STABLE_MOUNTS.first())
        });
    let display = if mount.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if portrait.1.display != display {
        portrait.1.display = display;
    }
    if let Some(m) = mount {
        if *last_mount != Some(m.icon_path) {
            portrait.0.image = assets.load(m.icon_path);
            *last_mount = Some(m.icon_path);
        }
    }
    let caption = if player.is_some_and(|p| p.kind == DefinitionKind::Rider) {
        i18n::tr(locale, TextKey::OnFootTag)
    } else {
        ""
    };
    if foot.0 != caption {
        foot.0 = caption.to_owned();
    }
    let count = frame
        .entities
        .iter()
        .filter(|e| {
            !e.local
                && e.life == EntityLife::Live
                && catalog.0.definition_id(e.content_ref).is_some_and(|p| {
                    matches!(p.kind, DefinitionKind::Mount | DefinitionKind::Rider)
                })
        })
        .count();
    let value = format!("● {count}");
    if badge.0 != value {
        badge.0 = value;
    }
    let _ = TextKey::NearbyPlayersSuffix;
}
