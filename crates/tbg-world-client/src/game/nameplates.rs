//! Floating nameplates (ADR-0025): a name and a health bar above every
//! visible mini-boss and the current target, placed from the camera each
//! frame. Presentation only.

use bevy::prelude::*;
use tbg_world_protocol::EntityLife;

use super::{
    GameCatalog, GameFrame, bodies::Bodies, hud::display_name, scene::WorldCamera,
    settings::SettingsState,
};

const PLATES: usize = 6;
const WIDTH_PX: f32 = 120.0;

#[derive(Component)]
pub(super) struct Plate(usize);

#[derive(Component)]
pub(super) struct PlateName;

#[derive(Component)]
pub(super) struct PlateFill;

pub(super) fn setup(mut commands: Commands) {
    for index in 0..PLATES {
        let plate = commands
            .spawn((
                Plate(index),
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
            TextFont::from_font_size(13.0),
            TextColor(Color::srgb(1.0, 0.86, 0.6)),
            TextShadow::default(),
            ChildOf(plate),
        ));
        let track = commands
            .spawn((
                Node {
                    width: px(WIDTH_PX * 0.7),
                    height: px(5),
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

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    bodies: Res<Bodies>,
    settings: Res<SettingsState>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut plates: Query<(&Plate, &mut Node, &Children)>,
    mut names: Query<&mut Text, With<PlateName>>,
    mut fills: Query<&mut Node, (With<PlateFill>, Without<Plate>)>,
    tracks: Query<&Children, Without<Plate>>,
) {
    let locale = settings.active_locale();
    let (camera, transform) = camera.into_inner();
    let shown: Vec<_> = frame
        .entities
        .iter()
        .filter(|entity| entity.life != EntityLife::Defeated && !entity.local)
        .filter_map(|entity| {
            let id = catalog.0.definition_id(entity.content_ref)?;
            let elite = catalog.0.species(id.key).is_some_and(|(region, species)| {
                region
                    .species()
                    .iter()
                    .all(|regular| regular.key() != species.key())
            });
            let targeted = frame.target == Some((entity.id, entity.generation));
            (elite || targeted).then_some((entity, id.key, elite))
        })
        .take(PLATES)
        .collect();
    for (plate, mut node, children) in &mut plates {
        let Some(&(entity, key, elite)) = shown.get(plate.0) else {
            node.display = Display::None;
            continue;
        };
        let key_pair = (entity.id, entity.generation);
        let top = bodies.shape(key_pair).map_or(1.2, |shape| shape.top);
        let at = Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * 0.01 + Vec3::Y * (top + 0.45);
        let Ok(screen) = camera.world_to_viewport(transform, at) else {
            node.display = Display::None;
            continue;
        };
        node.display = Display::Flex;
        node.left = px(screen.x - WIDTH_PX * 0.5);
        node.top = px(screen.y - 24.0);
        for child in children.iter() {
            if let Ok(mut text) = names.get_mut(child) {
                let name = display_name(locale, key);
                let label = if elite {
                    format!("{name} (mini-boss)")
                } else {
                    name
                };
                if text.0 != label {
                    text.0 = label;
                }
            }
            if let Ok(track) = tracks.get(child) {
                for fill in track.iter() {
                    if let Ok(mut fill) = fills.get_mut(fill) {
                        let share = f32::from(entity.hp) / f32::from(entity.max_hp.max(1));
                        fill.width = percent(share * 100.0);
                    }
                }
            }
        }
    }
}
