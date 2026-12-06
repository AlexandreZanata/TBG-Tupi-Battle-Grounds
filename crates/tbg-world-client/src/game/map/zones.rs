//! Survey ink and local HUD feedback for the server's inclusive sanctuary rectangles.

use super::icons::MapIcons;
use crate::frontier_ui;
use crate::game::{
    GameCatalog, GameFrame, i18n::Locale, settings::SettingsState, world_layout::rect,
};
use bevy::prelude::*;
use tbg_world_core::{
    Position, RegionId,
    content::{MapPalette, RegionDefinition},
};

pub(super) struct ZoneOverlay {
    zones: Vec<Rect>,
    palette: MapPalette,
}
impl ZoneOverlay {
    pub fn new(region: &RegionDefinition) -> Self {
        Self {
            zones: region.safe_zones().iter().copied().map(rect).collect(),
            palette: region.map_palette(),
        }
    }
    pub fn ink(&self, at: Vec2) -> ([u8; 3], f32) {
        let inside = self.zones.iter().any(|r| r.contains(at));
        let mut distance = f32::MAX;
        for zone in &self.zones {
            let offset = (at - zone.center()).abs() - zone.half_size();
            let sdf = offset.max(Vec2::ZERO).length() + offset.max_element().min(0.);
            distance = distance.min(sdf);
        }
        let edge = distance.abs();
        if edge < 0.36 && ((at.x + at.y) * 0.58).rem_euclid(1.) < 0.64 {
            return (
                if inside {
                    [185, 218, 157]
                } else {
                    [227, 150, 128]
                },
                (1. - edge / 0.48) * 0.92,
            );
        }
        if inside {
            (self.palette.safe, 0.22)
        } else {
            let hatch = (at.x - at.y).rem_euclid(5.) < 0.20;
            (self.palette.pvp, if hatch { 0.42 } else { 0.22 })
        }
    }
}

#[derive(Component)]
pub(in crate::game) struct ZoneBadge;
#[derive(Component)]
pub(in crate::game) struct ZoneIcon;
#[derive(Component)]
pub(in crate::game) struct ZoneNotice;
#[derive(Component)]
pub(in crate::game) struct ZoneTransition;
#[derive(Default)]
pub(in crate::game) struct Crossing {
    last: Option<(RegionId, bool)>,
    until: f32,
}

pub(super) fn setup(commands: &mut Commands, parent: Entity, icons: &MapIcons) {
    let row = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(5),
                padding: UiRect::axes(px(7), px(3)),
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::small_radius(),
                ..default()
            },
            BackgroundColor(frontier_ui::DEEP),
            BorderColor::all(frontier_ui::BORDER),
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        ZoneIcon,
        icons.image("safe"),
        Node {
            width: px(17),
            height: px(17),
            ..default()
        },
        ChildOf(row),
    ));
    commands.spawn((
        ZoneBadge,
        Text::new(""),
        TextFont::from_font_size(13.),
        TextColor(Color::WHITE),
        ChildOf(row),
    ));
    let notice = commands
        .spawn((
            ZoneTransition,
            super::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                top: px(86),
                left: percent(50),
                padding: UiRect::axes(px(12), px(5)),
                align_items: AlignItems::Center,
                column_gap: px(6),
                display: Display::None,
                border: UiRect::all(px(1)),
                ..default()
            },
            UiTransform::from_xy(percent(-50), px(0)),
            BorderColor::all(crate::game::hud::theme::PANEL_BORDER),
            BackgroundColor(crate::game::hud::theme::PANEL_BG),
        ))
        .id();
    commands.spawn((
        ZoneIcon,
        icons.image("safe"),
        Node {
            width: px(19),
            height: px(19),
            ..default()
        },
        ChildOf(notice),
    ));
    commands.spawn((
        ZoneNotice,
        Text::new(""),
        TextFont::from_font_size(13.),
        TextColor(Color::WHITE),
        ChildOf(notice),
    ));
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update_hud(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    icons: Res<MapIcons>,
    settings: Res<SettingsState>,
    clock: Res<Time>,
    mut last: Local<Crossing>,
    mut icons_ui: Query<&mut ImageNode, With<ZoneIcon>>,
    mut badge: Single<(&mut Text, &mut TextColor), (With<ZoneBadge>, Without<ZoneNotice>)>,
    mut notice: Single<&mut Text, (With<ZoneNotice>, Without<ZoneBadge>)>,
    mut panel: Single<&mut Node, With<ZoneTransition>>,
) {
    let region = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id).map(|r| (id, r)));
    let Some(((id, r), e)) = region.zip(frame.entities.iter().find(|e| e.local)) else {
        last.last = None;
        if panel.display != Display::None {
            panel.display = Display::None;
        }
        return;
    };
    let safe = r.is_safe_zone(Position::new(e.x_cm.round() as i32, e.z_cm.round() as i32));
    if last.last.is_some_and(|(_, was)| was != safe) {
        last.until = clock.elapsed_secs() + 2.;
    }
    last.last = Some((id, safe));
    let pt = settings.active_locale() == Locale::PtBr;
    let (name, transition) = match (pt, safe) {
        (true, true) => ("Zona segura", "Entrando em zona segura"),
        (true, false) => ("Zona PvP", "Entrando em zona PvP"),
        (false, true) => ("Safe zone", "Entering a safe zone"),
        (false, false) => ("PvP zone", "Entering a PvP zone"),
    };
    let shield = e.pvp_flags & 2 != 0;
    let tagged = e.pvp_flags & 1 != 0;
    let name = match (shield, tagged, pt) {
        (true, _, true) => "Proteção de renascimento",
        (true, _, false) => "Respawn protection",
        (_, true, true) => "Em combate · exposto",
        (_, true, false) => "In combat · vulnerable",
        _ => name,
    };
    let protected = shield || (safe && !tagged);
    let tile = icons.tile(if protected { "safe" } else { "pvp" });
    for mut image in &mut icons_ui {
        if image.rect != tile {
            image.rect = tile;
        }
    }
    if badge.0.0 != name {
        badge.0.0 = name.into();
    }
    let tint = if protected {
        frontier_ui::SUCCESS
    } else {
        frontier_ui::DANGER
    };
    badge.1.set_if_neq(TextColor(tint));
    if notice.0 != transition {
        notice.0 = transition.into();
    }
    let desired = if clock.elapsed_secs() < last.until {
        Display::Flex
    } else {
        Display::None
    };
    if panel.display != desired {
        panel.display = desired;
    }
}
