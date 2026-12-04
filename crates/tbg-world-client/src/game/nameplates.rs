//! Floating nameplates (`ADR-0025`, multiplayer parity): names and health bars
//! above live remote players, followed peers, parked mounts, mini-bosses, and the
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

struct Candidate<'a> {
    entity: &'a super::RenderEntity,
    priority: u8,
    dist_sq: f32,
    label: String,
    text_color: Color,
    bar_color: Color,
    /// ECO06: an outsider's or bandit's line, in its reputation's tint.
    standing: Option<(String, Color)>,
}

impl Candidate<'_> {
    /// Tint an explorer's plate by its row standing; citizens keep the plate as it was.
    fn with_standing(mut self, locale: i18n::Locale) -> Self {
        let standing = life::standing::decode(self.entity.standing);
        if standing.initiator {
            // The font has no crossed swords; "!" marks who struck first.
            self.label = format!("! {}", self.label);
        }
        if standing.reputation != Reputation::Citizen {
            let tint = life::standing::tint(standing.reputation);
            let line = life::text::standing(locale, standing.reputation, standing.notoriety);
            self.text_color = tint;
            self.bar_color = tint;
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

    let mut shown: Vec<Candidate<'_>> = frame
        .entities
        .iter()
        .filter(|entity| entity.life != EntityLife::Defeated && !entity.local)
        .filter_map(|entity| {
            let id = catalog.0.definition_id(entity.content_ref)?;
            let key_pair = (entity.id, entity.generation);
            let targeted = frame.target == Some(key_pair);
            let is_followed = followed == Some(key_pair);
            let is_player_kind = matches!(id.kind, DefinitionKind::Mount | DefinitionKind::Rider);
            let elite = id.kind == DefinitionKind::Creature
                && catalog.0.species(id.key).is_some_and(|(region, species)| {
                    region
                        .species()
                        .iter()
                        .all(|regular| regular.key() != species.key())
                });
            let dist_sq = Vec2::new(entity.draw_x_cm, entity.draw_z_cm).distance_squared(local_pos);

            if targeted {
                let mut label = display_name(locale, id.key);
                if elite {
                    label.push_str("  ♦");
                }
                let plate = Candidate {
                    entity,
                    priority: 0,
                    dist_sq,
                    label,
                    text_color: Color::srgb(1.0, 0.88, 0.64),
                    bar_color: Color::srgb(0.86, 0.22, 0.16),
                    standing: None,
                };
                Some(if is_player_kind {
                    plate.with_standing(locale)
                } else {
                    plate
                })
            } else if is_followed && is_player_kind {
                let plate = Candidate {
                    entity,
                    priority: 1,
                    dist_sq,
                    label: format!(
                        "› {} #{}",
                        i18n::tr(locale, TextKey::ExplorerPrefix),
                        entity.id
                    ),
                    text_color: Color::srgb(0.54, 0.94, 1.0),
                    bar_color: Color::srgb(0.20, 0.62, 0.98),
                    standing: None,
                };
                Some(plate.with_standing(locale))
            } else if is_player_kind && entity.life == EntityLife::Live {
                let plate = Candidate {
                    entity,
                    priority: 2,
                    dist_sq,
                    label: format!(
                        "{} #{}",
                        i18n::tr(locale, TextKey::ExplorerPrefix),
                        entity.id
                    ),
                    text_color: Color::srgb(0.68, 0.90, 1.0),
                    bar_color: Color::srgb(0.18, 0.54, 0.92),
                    standing: None,
                };
                Some(plate.with_standing(locale))
            } else if elite {
                Some(Candidate {
                    entity,
                    priority: 3,
                    dist_sq,
                    label: format!("♦  {}", display_name(locale, id.key)),
                    text_color: Color::srgb(1.0, 0.78, 0.42),
                    bar_color: Color::srgb(0.90, 0.34, 0.16),
                    standing: None,
                })
            } else if id.kind == DefinitionKind::Mount && entity.life == EntityLife::Parked {
                Some(Candidate {
                    entity,
                    priority: 4,
                    dist_sq,
                    label: format!(
                        "{} · {}",
                        i18n::tr(locale, TextKey::ParkedMountPrefix),
                        display_name(locale, id.key)
                    ),
                    text_color: Color::srgb(0.82, 0.78, 0.68),
                    bar_color: Color::srgb(0.45, 0.56, 0.66),
                    standing: None,
                })
            } else {
                None
            }
        })
        .collect();
    shown.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
    });
    shown.truncate(PLATES);

    for (plate, mut node, children) in &mut plates {
        let Some(candidate) = shown.get(plate.0) else {
            hide(&mut node);
            continue;
        };
        let entity = candidate.entity;
        let key_pair = (entity.id, entity.generation);
        let top = bodies.shape(key_pair).map_or(1.2, |shape| shape.top);
        let at = Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * 0.01 + Vec3::Y * (top + 0.45);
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
