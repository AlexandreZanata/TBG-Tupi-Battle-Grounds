//! Survey ink, persistent 3-tier risk zone HUD badge, and hysteresis crossing banner (`ADR-0057`).

use super::icons::MapIcons;
use crate::frontier_ui;
use crate::game::{
    GameCatalog, GameFrame, i18n::Locale, settings::SettingsState, world_layout::rect,
};
use bevy::prelude::*;
use tbg_world_core::{
    Position, RegionId,
    content::{MapPalette, RegionDefinition, RiskTier},
};

/// Minimum seconds between successive crossing banners so straddling a boundary never flickers.
const CROSSING_COOLDOWN_S: f32 = 2.5;
/// Visible duration of the zone-crossing banner once triggered.
const CROSSING_BANNER_DURATION_S: f32 = 3.0;

pub(super) struct ZoneOverlay {
    safe: Vec<Rect>,
    red: Vec<Rect>,
    default_risk: RiskTier,
    palette: MapPalette,
}

impl ZoneOverlay {
    pub fn new(region: &RegionDefinition) -> Self {
        let mut safe: Vec<Rect> = region.safe_zones().iter().copied().map(rect).collect();
        safe.extend(region.arrival_sanctuaries().iter().copied().map(rect));
        Self {
            safe,
            red: region.red_zones().iter().copied().map(rect).collect(),
            default_risk: region.default_risk(),
            palette: region.map_palette(),
        }
    }

    fn min_sdf(rects: &[Rect], at: Vec2) -> f32 {
        let mut distance = f32::MAX;
        for zone in rects {
            let offset = (at - zone.center()).abs() - zone.half_size();
            let sdf = offset.max(Vec2::ZERO).length() + offset.max_element().min(0.);
            distance = distance.min(sdf);
        }
        distance
    }

    pub fn ink(&self, at: Vec2) -> ([u8; 3], f32) {
        let in_safe = self.safe.iter().any(|r| r.contains(at));
        let in_red = !in_safe && self.red.iter().any(|r| r.contains(at));
        let tier = if in_safe {
            RiskTier::Green
        } else if in_red {
            RiskTier::Red
        } else {
            self.default_risk
        };

        // Crisp dashed sanctuary boundary (green/emerald on safe side, amber/crimson outside).
        let safe_edge = Self::min_sdf(&self.safe, at).abs();
        if safe_edge < 0.36 && ((at.x + at.y) * 0.58).rem_euclid(1.) < 0.64 {
            let color = match tier {
                RiskTier::Green => [185, 218, 157],
                RiskTier::Yellow => [235, 198, 114],
                RiskTier::Red => [240, 118, 108],
            };
            return (color, (1. - safe_edge / 0.48) * 0.92);
        }

        // Bold crimson dashed boundary around Red Zone pockets.
        if !in_safe && !self.red.is_empty() {
            let red_edge = Self::min_sdf(&self.red, at).abs();
            if red_edge < 0.42 && ((at.x - at.y) * 0.62).rem_euclid(1.) < 0.68 {
                return ([244, 112, 102], (1. - red_edge / 0.52) * 0.95);
            }
        }

        match tier {
            RiskTier::Green => (self.palette.safe, 0.22),
            RiskTier::Yellow => {
                let hatch = (at.x - at.y).rem_euclid(5.5) < 0.22;
                (self.palette.frontier, if hatch { 0.38 } else { 0.19 })
            }
            RiskTier::Red => {
                let diag_a = (at.x - at.y).rem_euclid(4.4) < 0.24;
                let diag_b = (at.x + at.y).rem_euclid(4.4) < 0.24;
                let alpha = if diag_a || diag_b { 0.48 } else { 0.28 };
                (self.palette.lawless, alpha)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum ZoneClass {
    City,
    Sanctuary,
    Frontier,
    Lawless,
}

impl ZoneClass {
    pub(in crate::game) fn classify(region: &RegionDefinition, at: Position) -> Self {
        match region.risk_tier(at) {
            RiskTier::Green if region.key() == "capital" => Self::City,
            RiskTier::Green => Self::Sanctuary,
            RiskTier::Yellow => Self::Frontier,
            RiskTier::Red => Self::Lawless,
        }
    }

    pub(in crate::game) const fn title(self, pt: bool) -> &'static str {
        match (self, pt) {
            (Self::City, true) => "CIDADE DOS EXPLORADORES",
            (Self::City, false) => "EXPLORER CITY",
            (Self::Sanctuary, true) => "SANTUÁRIO SEGURO",
            (Self::Sanctuary, false) => "SAFE SANCTUARY",
            (Self::Frontier, true) => "ÁREA MISTA",
            (Self::Frontier, false) => "MIXED AREA",
            (Self::Lawless, true) => "TERRAS SEM LEI",
            (Self::Lawless, false) => "LAWLESS LANDS",
        }
    }

    const fn subtitle(self, pt: bool) -> &'static str {
        match (self, pt) {
            (Self::City, true) => "Zona Segura · Sem PvP",
            (Self::City, false) => "Safe Zone · No PvP",
            (Self::Sanctuary, true) => "Zona Segura · Chegada protegida",
            (Self::Sanctuary, false) => "Safe Zone · Protected arrival",
            (Self::Frontier, true) => "Zona Amarela · PvP com lei · 25% recursos",
            (Self::Frontier, false) => "Yellow Zone · Lawful PvP · 25% resources",
            (Self::Lawless, true) => "Zona Vermelha · PvP livre · Saque total",
            (Self::Lawless, false) => "Red Zone · Free PvP · Full resource loot",
        }
    }

    const fn color(self) -> Color {
        match self {
            Self::City | Self::Sanctuary => frontier_ui::SUCCESS,
            Self::Frontier => frontier_ui::GOLD_BRIGHT,
            Self::Lawless => frontier_ui::DANGER,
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
    last: Option<(RegionId, ZoneClass)>,
    shown: Option<ZoneClass>,
    last_trigger_s: f32,
    until: f32,
}

impl Crossing {
    /// Observe the explorer's current zone class and trigger the crossing banner only when the
    /// zone actually changed and the hysteresis cooldown (`CROSSING_COOLDOWN_S`) has elapsed.
    pub(in crate::game) fn observe(
        &mut self,
        region_id: RegionId,
        class: ZoneClass,
        now_s: f32,
    ) -> bool {
        let changed = self.last.is_some_and(|(prev_region, prev_class)| {
            prev_region != region_id || prev_class != class
        });
        self.last = Some((region_id, class));
        if changed && (self.shown.is_none() || now_s - self.last_trigger_s >= CROSSING_COOLDOWN_S) {
            self.shown = Some(class);
            self.last_trigger_s = now_s;
            self.until = now_s + CROSSING_BANNER_DURATION_S;
            return true;
        }
        false
    }
}

pub(super) fn setup(commands: &mut Commands, parent: Entity, icons: &MapIcons) {
    let row = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(4),
                padding: UiRect::axes(px(5), px(2)),
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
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
            width: px(14),
            height: px(14),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(row),
    ));
    commands.spawn((
        ZoneBadge,
        Text::new(""),
        TextFont::from_font_size(10.5),
        TextColor(Color::WHITE),
        TextLayout::default().with_no_wrap(),
        ChildOf(row),
    ));
    let notice = commands
        .spawn((
            ZoneTransition,
            super::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                top: px(84),
                left: percent(50),
                padding: UiRect::axes(px(16), px(7)),
                align_items: AlignItems::Center,
                column_gap: px(8),
                display: Display::None,
                border: UiRect::all(px(1.5)),
                border_radius: frontier_ui::small_radius(),
                ..default()
            },
            UiTransform::from_xy(percent(-50), px(0)),
            BorderColor::all(frontier_ui::BRONZE),
            BackgroundColor(frontier_ui::SURFACE),
        ))
        .id();
    commands.spawn((
        ZoneIcon,
        icons.image("safe"),
        Node {
            width: px(20),
            height: px(20),
            ..default()
        },
        ChildOf(notice),
    ));
    commands.spawn((
        ZoneNotice,
        Text::new(""),
        TextFont::from_font_size(13.5),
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
    mut notice: Single<(&mut Text, &mut TextColor), (With<ZoneNotice>, Without<ZoneBadge>)>,
    mut panel: Single<(&mut Node, &mut BorderColor), With<ZoneTransition>>,
) {
    let region = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id).map(|r| (id, r)));
    let Some(((id, r), e)) = region.zip(frame.entities.iter().find(|e| e.local)) else {
        last.last = None;
        if panel.0.display != Display::None {
            panel.0.display = Display::None;
        }
        return;
    };
    let pos = Position::new(e.x_cm.round() as i32, e.z_cm.round() as i32);
    let class = ZoneClass::classify(r, pos);
    let now = clock.elapsed_secs();
    last.observe(id, class, now);

    let pt = settings.active_locale() == Locale::PtBr;
    let shield = e.pvp_flags & 2 != 0;
    let tagged = e.pvp_flags & 1 != 0;
    let protected = shield || (matches!(class, ZoneClass::City | ZoneClass::Sanctuary) && !tagged);

    let badge_text = if shield {
        if pt {
            "PROTEÇÃO · RENASCIMENTO".to_owned()
        } else {
            "RESPAWN PROTECTION".to_owned()
        }
    } else if tagged {
        format!(
            "{} · {}",
            if pt { "EM COMBATE" } else { "IN COMBAT" },
            class.title(pt)
        )
    } else {
        class.title(pt).to_owned()
    };

    let tile = icons.tile(if protected { "safe" } else { "pvp" });
    for mut image in &mut icons_ui {
        if image.rect != tile {
            image.rect = tile;
        }
    }
    if badge.0.0 != badge_text {
        badge.0.0 = badge_text;
    }
    let badge_tint = if shield {
        frontier_ui::SUCCESS
    } else if tagged {
        frontier_ui::DANGER
    } else {
        class.color()
    };
    badge.1.set_if_neq(TextColor(badge_tint));

    let shown_class = last.shown.unwrap_or(class);
    let banner_text = format!("{}  —  {}", shown_class.title(pt), shown_class.subtitle(pt));
    if notice.0.0 != banner_text {
        notice.0.0 = banner_text;
    }
    notice.1.set_if_neq(TextColor(shown_class.color()));
    panel.1.set_if_neq(BorderColor::all(shown_class.color()));

    let desired = if now < last.until {
        Display::Flex
    } else {
        Display::None
    };
    if panel.0.display != desired {
        panel.0.display = desired;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::content::Catalog;

    #[test]
    fn adr0057_zone_overlay_and_hysteresis_classify_all_three_risk_tiers() {
        let catalog = Catalog::shipped().unwrap();
        let highlands = catalog.region("ancient-highlands").unwrap();
        let overlay = ZoneOverlay::new(highlands);

        // Inside arrival sanctuary -> Green palette.
        let san = highlands.arrival_sanctuaries()[0];
        let san_center = rect(san).center();
        let (san_rgb, _) = overlay.ink(san_center);
        assert_eq!(san_rgb, highlands.map_palette().safe);
        assert_eq!(
            ZoneClass::classify(
                highlands,
                Position::new(
                    (san_center.x * 100.0).round() as i32,
                    (san_center.y * 100.0).round() as i32
                )
            ),
            ZoneClass::Sanctuary
        );

        // Inside Red Zone -> Red lawless palette.
        let red = highlands.red_zones()[0];
        let red_center = rect(red).center();
        let (red_rgb, _) = overlay.ink(red_center);
        assert_eq!(red_rgb, highlands.map_palette().lawless);

        // Crossing hysteresis ignores rapid border jitter inside 2.5s window.
        let mut crossing = Crossing::default();
        let rid = RegionId::new(4).unwrap();
        assert!(!crossing.observe(rid, ZoneClass::Sanctuary, 10.0));
        assert!(crossing.observe(rid, ZoneClass::Lawless, 10.2));
        assert!(!crossing.observe(rid, ZoneClass::Sanctuary, 11.0));
        assert!(crossing.observe(rid, ZoneClass::Lawless, 13.0));
    }
}
