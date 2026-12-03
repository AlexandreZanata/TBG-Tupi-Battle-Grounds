//! The explorer crest displays the accepted mount portrait, on-foot state and nearby count.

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
    let frame = commands
        .spawn((
            Node {
                width: px(64),
                height: px(64),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(10)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(PANEL_BORDER),
            BackgroundColor(CARD_BG),
            ChildOf(row),
        ))
        .id();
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
        TextFont::from_font_size(11.),
        TextColor(TEXT_IVORY),
        ChildOf(frame),
    ));
}

pub(super) fn badge(commands: &mut Commands, row: Entity) {
    commands.spawn((
        NearbyBadge,
        Text::new(""),
        TextLayout::default().with_no_wrap(),
        TextFont::from_font_size(11.),
        TextColor(Color::srgb_u8(143, 220, 213)),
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
    if let Some(m) = mount {
        portrait.1.display = Display::Flex;
        if *last_mount != Some(m.icon_path) {
            portrait.0.image = assets.load(m.icon_path);
            *last_mount = Some(m.icon_path);
        }
    } else {
        portrait.1.display = Display::None;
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
    let value = format!(
        "●  {count} {}",
        i18n::tr(locale, TextKey::NearbyPlayersSuffix)
    );
    if badge.0 != value {
        badge.0 = value;
    }
}
