//! Floating nameplates (`ADR-0025`, multiplayer parity): names and health bars
//! above named local players, live remote players, followed peers, parked mounts, mini-bosses, and the
//! active target, layered behind HUD panels (`GlobalZIndex(-10)`). Presentation only.

use bevy::prelude::*;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use tbg_world_core::Reputation;

use super::{
    GameCatalog, GameFrame,
    bodies::Bodies,
    hud::display_name,
    i18n::{self, TextKey},
    life,
    orders::{Order, Orders},
    scene::WorldCamera,
    settings::SettingsState,
};

const PLATES: usize = 16;
const WIDTH_PX: f32 = 168.0;

#[derive(Component)]
pub(super) struct Plate(usize);

#[derive(Component)]
pub(super) struct PlateName;

#[derive(Component)]
pub(super) struct PlateFill;

/// ECO06: an explorer's reputation line ("Forasteiro", "Bandido · Perigoso").
#[derive(Component)]
pub(super) struct PlateStanding;

pub(super) fn setup(mut commands: Commands) {
    for index in 0..PLATES {
        let plate = commands
            .spawn((
                Plate(index),
                crate::game::map::GameplayHud,
                GlobalZIndex(-10),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(WIDTH_PX),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(2),
                    display: Display::None,
                    ..default()
                },
            ))
            .id();
        commands.spawn((
            PlateName,
            Text::new(""),
            TextFont::from_font_size(12.5),
            TextColor(Color::srgb(1.0, 0.86, 0.6)),
            TextShadow {
                offset: Vec2::splat(1.),
                color: Color::srgba(0., 0., 0., 0.7),
            },
            ChildOf(plate),
        ));
        commands.spawn((
            PlateStanding,
            Text::new(""),
            TextFont::from_font_size(11.0),
            TextColor(Color::WHITE),
            TextShadow {
                offset: Vec2::splat(1.),
                color: Color::srgba(0., 0., 0., 0.7),
            },
            Node {
                display: Display::None,
                ..default()
            },
            ChildOf(plate),
        ));
        let track = commands
            .spawn((
                Node {
                    width: px(WIDTH_PX * 0.54),
                    height: px(4),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
                ChildOf(plate),
            ))
            .id();
        commands.spawn((
            PlateFill,
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgb(0.86, 0.22, 0.16)),
            ChildOf(track),
        ));
    }
}

/// Which plate an entity earns. Plates are ranked by this and distance before any text is
/// built, so a crowd formats labels only for the plates on screen.
#[derive(Clone, Copy)]
enum PlateKind {
    /// The active target; an explorer's also shows its standing.
    Target {
        elite: bool,
        explorer: bool,
        bandit_org: Option<tbg_world_core::content::BanditOrg>,
    },
    Followed,
    Explorer,
    Bandit {
        org: tbg_world_core::content::BanditOrg,
        elite: bool,
    },
    Elite,
    ParkedMount,
}

impl PlateKind {
    const fn priority(self) -> u8 {
        match self {
            Self::Target { .. } => 0,
            Self::Followed => 1,
            Self::Explorer => 2,
            Self::Bandit { elite: true, .. } => 3,
            Self::Elite => 3,
            Self::Bandit { elite: false, .. } => 4,
            Self::ParkedMount => 5,
        }
    }
}

fn bandit_org_line(
    locale: i18n::Locale,
    org: tbg_world_core::content::BanditOrg,
    level: u16,
) -> (String, Color) {
    use tbg_world_core::content::BanditOrg;
    let (name, color) = match (locale, org) {
        (i18n::Locale::PtBr, BanditOrg::AshClaw) => {
            ("Garra de Cinza", Color::srgb(0.96, 0.44, 0.32))
        }
        (i18n::Locale::EnUs, BanditOrg::AshClaw) => {
            ("Ashclaw Raiders", Color::srgb(0.96, 0.44, 0.32))
        }
        (i18n::Locale::PtBr, BanditOrg::IronFang) => {
            ("Dente de Ferro", Color::srgb(0.95, 0.32, 0.28))
        }
        (i18n::Locale::EnUs, BanditOrg::IronFang) => {
            ("Ironfang Syndicate", Color::srgb(0.95, 0.32, 0.28))
        }
        (i18n::Locale::PtBr, BanditOrg::FrostCrown) => {
            ("Coroa de Geada", Color::srgb(0.88, 0.36, 0.62))
        }
        (i18n::Locale::EnUs, BanditOrg::FrostCrown) => {
            ("Frost Crown Cartel", Color::srgb(0.88, 0.36, 0.62))
        }
    };
    let lvl_tag = match locale {
        i18n::Locale::PtBr => format!("{name} · Nv {level}"),
        i18n::Locale::EnUs => format!("{name} · Lv {level}"),
    };
    (lvl_tag, color)
}

struct Pick<'a> {
    entity: &'a super::RenderEntity,
    key: &'a str,
    kind: PlateKind,
    dist_sq: f32,
    /// Wire 1.25: the explorer's public name, when this connection received one.
    name: Option<&'a str>,
}

struct Candidate<'a> {
    entity: &'a super::RenderEntity,
    label: String,
    text_color: Color,
    bar_color: Color,
    /// ECO06: an outsider's or bandit's line, in its reputation's tint.
    standing: Option<(String, Color)>,
}

impl<'a> Candidate<'a> {
    /// The text and tints of a plate that made the cut.
    fn new(
        pick: &Pick<'a>,
        locale: i18n::Locale,
        palette: &tbg_world_protocol::NameplatePalette,
    ) -> Self {
        let entity = pick.entity;
        let plate = |label, text_color, bar_color| Candidate {
            entity,
            label,
            text_color,
            bar_color,
            standing: None,
        };
        let who = || {
            pick.name.map_or_else(
                || {
                    format!(
                        "{} #{}",
                        i18n::tr(locale, TextKey::ExplorerPrefix),
                        entity.id
                    )
                },
                str::to_owned,
            )
        };
        match pick.kind {
            PlateKind::Target {
                elite,
                explorer,
                bandit_org,
            } => {
                let mut label = pick
                    .name
                    .map_or_else(|| display_name(locale, pick.key), str::to_owned);
                if elite {
                    label.push_str("  ♦");
                }
                let mut plate = plate(
                    label,
                    if bandit_org.is_some() {
                        Color::srgb(1.0, 0.38, 0.32)
                    } else {
                        Color::srgb(1.0, 0.88, 0.64)
                    },
                    Color::srgb(0.86, 0.22, 0.16),
                );
                if explorer {
                    plate.with_standing(locale, palette)
                } else {
                    if let Some(org) = bandit_org {
                        plate.standing = Some(bandit_org_line(locale, org, entity.level));
                    }
                    plate
                }
            }
            PlateKind::Bandit { org, elite } => {
                let name = if elite {
                    format!("♦  {}", display_name(locale, pick.key))
                } else {
                    display_name(locale, pick.key)
                };
                let (org_text, org_color) = bandit_org_line(locale, org, entity.level);
                let mut out = plate(
                    name,
                    if elite {
                        Color::srgb(1.0, 0.42, 0.30)
                    } else {
                        Color::srgb(0.95, 0.34, 0.28)
                    },
                    Color::srgb(0.84, 0.18, 0.16),
                );
                out.standing = Some((org_text, org_color));
                out
            }
            PlateKind::Followed => plate(
                format!("› {}", who()),
                Color::srgb(0.54, 0.94, 1.0),
                Color::srgb(0.20, 0.62, 0.98),
            )
            .with_standing(locale, palette),
            PlateKind::Explorer => plate(
                who(),
                Color::srgb(0.68, 0.90, 1.0),
                Color::srgb(0.18, 0.54, 0.92),
            )
            .with_standing(locale, palette),
            PlateKind::Elite => plate(
                format!("♦  {}", display_name(locale, pick.key)),
                Color::srgb(1.0, 0.78, 0.42),
                Color::srgb(0.90, 0.34, 0.16),
            ),
            PlateKind::ParkedMount => plate(
                format!(
                    "{} · {}",
                    i18n::tr(locale, TextKey::ParkedMountPrefix),
                    display_name(locale, pick.key)
                ),
                Color::srgb(0.82, 0.78, 0.68),
                Color::srgb(0.45, 0.56, 0.66),
            ),
        }
    }

    /// Tint every explorer's nameplate by the server-defined color for its row standing
    /// (`ADR-0063`). Non-citizen statuses (Vigilante, Outsider, Fugitive, Bandit) also display
    /// their localized status line below the name.
    fn with_standing(
        mut self,
        locale: i18n::Locale,
        palette: &tbg_world_protocol::NameplatePalette,
    ) -> Self {
        let standing = life::standing::decode(self.entity.standing);
        if standing.initiator {
            // The font has no crossed swords; "!" marks who struck first.
            self.label = format!("! {}", self.label);
        }
        let tint = life::standing::tint_with(palette, standing.reputation);
        self.text_color = tint;
        self.bar_color = tint;
        if standing.reputation != Reputation::Citizen {
            let line = life::text::standing(locale, standing.reputation, standing.notoriety);
            self.standing = Some((line, tint));
        }
        self
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    bodies: Res<Bodies>,
    orders: Res<Orders>,
    settings: Res<SettingsState>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut plates: Query<(&Plate, &mut Node, &Children)>,
    mut names: Query<(&mut Text, &mut TextColor), (With<PlateName>, Without<PlateStanding>)>,
    mut standings: Query<
        (&mut Text, &mut TextColor, &mut Node),
        (With<PlateStanding>, Without<Plate>, Without<PlateFill>),
    >,
    mut fills: Query<(&mut Node, &mut BackgroundColor), (With<PlateFill>, Without<Plate>)>,
    tracks: Query<&Children, Without<Plate>>,
    ground: Res<super::world_dressing::Dressing>,
) {
    let locale = settings.active_locale();
    let (camera, transform) = camera.into_inner();
    let local_pos = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map_or(Vec2::ZERO, |entity| {
            Vec2::new(entity.draw_x_cm, entity.draw_z_cm)
        });
    let followed = match orders.order {
        Order::Follow(key) => Some(key),
        _ => None,
    };

    let mut picks: Vec<Pick<'_>> = frame
        .entities
        .iter()
        .filter(|entity| entity.life != EntityLife::Defeated)
        .filter_map(|entity| {
            let id = catalog.0.definition_id(entity.content_ref)?;
            let key_pair = (entity.id, entity.generation);
            let explorer = matches!(id.kind, DefinitionKind::Mount | DefinitionKind::Rider);
            let public_name = frame
                .public_identity(entity)
                .filter(|_| explorer)
                .map(|identity| identity.display_name.as_str());
            // The own plate shows only once the explorer has a public name.
            if entity.local && public_name.is_none() {
                return None;
            }
            let elite = id.kind == DefinitionKind::Creature
                && catalog.0.species(id.key).is_some_and(|(region, species)| {
                    region
                        .species()
                        .iter()
                        .all(|regular| regular.key() != species.key())
                });
            let bandit_org = if id.kind == DefinitionKind::Creature {
                catalog
                    .0
                    .species(id.key)
                    .and_then(|(_, species)| species.bandit())
                    .map(|b| b.org)
            } else {
                None
            };
            let kind = if frame.target == Some(key_pair) {
                PlateKind::Target {
                    elite,
                    explorer,
                    bandit_org,
                }
            } else if followed == Some(key_pair) && explorer {
                PlateKind::Followed
            } else if explorer && entity.life == EntityLife::Live {
                PlateKind::Explorer
            } else if let Some(org) = bandit_org {
                PlateKind::Bandit { org, elite }
            } else if elite {
                PlateKind::Elite
            } else if id.kind == DefinitionKind::Mount && entity.life == EntityLife::Parked {
                PlateKind::ParkedMount
            } else {
                return None;
            };
            let dist_sq = Vec2::new(entity.draw_x_cm, entity.draw_z_cm).distance_squared(local_pos);
            Some(Pick {
                entity,
                key: id.key,
                kind,
                dist_sq,
                name: public_name,
            })
        })
        .collect();
    picks.sort_by(|a, b| {
        a.kind
            .priority()
            .cmp(&b.kind.priority())
            .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
    });
    picks.truncate(PLATES);
    let palette = frame.nameplate_palette();
    let shown: Vec<Candidate<'_>> = picks
        .iter()
        .map(|pick| Candidate::new(pick, locale, &palette))
        .collect();

    for (plate, mut node, children) in &mut plates {
        let Some(candidate) = shown.get(plate.0) else {
            hide(&mut node);
            continue;
        };
        let entity = candidate.entity;
        let key_pair = (entity.id, entity.generation);
        let top = bodies.shape(key_pair).map_or(1.2, |shape| shape.top);
        let foot = ground.lift(Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * 0.01);
        let at = foot + Vec3::Y * (top + 0.45);
        let Ok(screen) = camera.world_to_viewport(transform, at) else {
            hide(&mut node);
            continue;
        };
        place(
            &mut node,
            px(screen.x - WIDTH_PX * 0.5),
            px(screen.y - 24.0),
        );
        for child in children.iter() {
            if let Ok((mut text, mut color)) = names.get_mut(child) {
                if text.0 != candidate.label {
                    text.0 = candidate.label.clone();
                }
                color.set_if_neq(TextColor(candidate.text_color));
            }
            if let Ok((mut text, mut color, mut line)) = standings.get_mut(child) {
                let (value, tint) = candidate
                    .standing
                    .clone()
                    .unwrap_or((String::new(), Color::WHITE));
                let display = if value.is_empty() {
                    Display::None
                } else {
                    Display::Flex
                };
                if line.display != display {
                    line.display = display;
                }
                if text.0 != value {
                    text.0 = value;
                }
                color.set_if_neq(TextColor(tint));
            }
            if let Ok(track) = tracks.get(child) {
                for fill in track.iter() {
                    if let Ok((mut fill, mut fill_color)) = fills.get_mut(fill) {
                        let share = f32::from(entity.hp) / f32::from(entity.max_hp.max(1));
                        let width = percent(share * 100.0);
                        if fill.width != width {
                            fill.width = width;
                        }
                        fill_color.set_if_neq(BackgroundColor(candidate.bar_color));
                    }
                }
            }
        }
    }
}

// Plates write only on a change: any write marks the component changed, and a changed
// `Node` costs a UI layout pass even when the value is the same (unused slots were
// rewritten every frame).
fn hide(node: &mut Mut<Node>) {
    if node.display != Display::None {
        node.display = Display::None;
    }
}

fn place(node: &mut Mut<Node>, left: Val, top: Val) {
    if node.display != Display::Flex || node.left != left || node.top != top {
        node.display = Display::Flex;
        node.left = left;
        node.top = top;
    }
}
