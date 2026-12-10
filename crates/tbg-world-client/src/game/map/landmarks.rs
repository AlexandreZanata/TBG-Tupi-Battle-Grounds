//! Region-defined travel pins project clickable icons and localized labels onto each chart.

use super::{
    MapScale, MapSketch, TacticalMap, atlas_focus, fog,
    icons::MapIcons,
    in_radar_disc,
    layout::Sheet,
    places::{self, Landmark},
    viewport, window_bounds,
};
use crate::frontier_ui::{self, DEEP};
use crate::game::{GameCatalog, GameFrame, settings::SettingsState};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::RegionId;

#[derive(Component)]
pub(in crate::game) struct PlacePin {
    pub scale: MapScale,
    pub(super) region: RegionId,
    pub(super) place: Landmark,
}
#[derive(Component)]
pub(in crate::game) struct PlaceCaption;
#[derive(Component)]
pub(in crate::game) struct PlaceArt;
/// The minimap tracks one region. Open atlas tiles build their pins only as they are brought into view.
#[derive(Resource, Default)]
pub(in crate::game) struct PinRegion {
    mini: Option<RegionId>,
    atlas: std::collections::BTreeSet<RegionId>,
}

impl PinRegion {
    pub(super) fn forget_atlas(&mut self) {
        self.atlas.clear();
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn populate(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut current: ResMut<PinRegion>,
    state: Res<TacticalMap>,
    icons: Res<MapIcons>,
    sheets: Query<(Entity, &Sheet)>,
    old: Query<(Entity, &PlacePin)>,
) {
    let scale = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let Some((sheet, _)) = sheets.iter().find(|(_, s)| s.0 == scale) else {
        return;
    };
    if scale == MapScale::Mini {
        let Some(id) = frame.region_id else { return };
        if current.mini == Some(id) {
            return;
        }
        for (entity, pin) in &old {
            if pin.scale == scale {
                commands.entity(entity).despawn();
            }
        }
        current.mini = Some(id);
        if let Some(region) = catalog.0.region_by_id(id) {
            spawn_pins(
                &mut commands,
                sheet,
                scale,
                id,
                places::landmarks(region),
                &icons,
            );
        }
        return;
    }
    let Some(window) = state
        .viewport
        .retained_bounds(atlas_focus(&frame, &catalog.0))
    else {
        return;
    };
    for region in catalog.0.regions() {
        let Some(id) = catalog.0.region_id(region.key()) else {
            continue;
        };
        let clip = window.intersect(viewport::world_bounds(region));
        if clip.width() > 0. && clip.height() > 0. && !current.atlas.contains(&id) {
            let local = crate::game::world_layout::rect(region.bounds());
            if fog::FogView::from_frame(id, local, frame.discovery.as_deref()).has_survey() {
                current.atlas.insert(id);
                spawn_pins(
                    &mut commands,
                    sheet,
                    scale,
                    id,
                    places::landmarks(region),
                    &icons,
                );
            }
        }
    }
}

fn spawn_pins(
    commands: &mut Commands,
    sheet: Entity,
    scale: MapScale,
    region: RegionId,
    places: Vec<Landmark>,
    icons: &MapIcons,
) {
    let full = scale == MapScale::Full;
    for place in places {
        let tint = place.color();
        let pin = commands
            .spawn((
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    align_items: AlignItems::Center,
                    column_gap: px(3),
                    padding: if full && !place.service {
                        UiRect::right(px(4))
                    } else {
                        UiRect::ZERO
                    },
                    border_radius: frontier_ui::small_radius(),
                    display: Display::None,
                    ..default()
                },
                UiTransform::IDENTITY,
                ZIndex(3),
                ChildOf(sheet),
            ))
            .id();
        if full && !place.service {
            commands
                .entity(pin)
                .insert(BackgroundColor(DEEP.with_alpha(0.94)));
        }
        let size = if full { 24. } else { 17. };
        let mut art = commands.spawn((
            PlaceArt,
            icons.image(&place.data.icon),
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(pin),
        ));
        if full {
            art.insert(RelativeCursorPosition::default());
            commands.spawn((
                PlaceCaption,
                if place.service {
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(-18),
                        padding: UiRect::horizontal(px(4)),
                        ..default()
                    }
                } else {
                    Node::default()
                },
                BackgroundColor(if place.service { DEEP } else { Color::NONE }),
                if place.service {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                Text::new(""),
                TextLayout::default().with_no_wrap(),
                TextFont::from_font_size(12.),
                TextColor(tint),
                ChildOf(pin),
            ));
        }
        commands.entity(pin).insert(PlacePin {
            scale,
            region,
            place,
        });
    }
}

pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    state: Res<TacticalMap>,
    sketch: Option<Res<MapSketch>>,
    settings: Res<SettingsState>,
    time: Res<Time>,
    mut pins: Query<
        (
            &PlacePin,
            &ComputedNode,
            &Children,
            &mut Node,
            &mut UiTransform,
            &RelativeCursorPosition,
            &mut ZIndex,
        ),
        Without<PlaceCaption>,
    >,
    mut labels: Query<(&mut Text, &mut Visibility, &mut Node), With<PlaceCaption>>,
    mut images: Query<&mut ImageNode, With<PlaceArt>>,
) {
    let Some(sketch) = sketch else {
        return;
    };
    let scale = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let Some(local_window) = window_bounds(&state, scale, &frame, &sketch, &catalog.0) else {
        return;
    };
    let global_window = state
        .viewport
        .retained_bounds(atlas_focus(&frame, &catalog.0));
    let locale = settings.active_locale();
    for (pin, computed, children, mut node, mut transform, cursor, mut layer) in &mut pins {
        if pin.scale != scale {
            continue;
        }
        let Some(region) = catalog.0.region_by_id(pin.region) else {
            continue;
        };
        let window = if scale == MapScale::Full {
            viewport::translate(
                global_window.unwrap_or(local_window),
                -viewport::world_offset(region),
            )
        } else {
            local_window
        };
        let place = &pin.place;
        let fog = fog::FogView::from_frame(
            pin.region,
            crate::game::world_layout::rect(region.bounds()),
            frame.discovery.as_deref(),
        );
        if !in_radar_disc(scale, window, place.at) || !fog.is_surveyed(place.at) {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        }
        let pos = (place.at - window.min) / window.size();
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let hovered = cursor.cursor_over();
        if scale == MapScale::Mini || place.service {
            let size = if scale == MapScale::Mini { 17. } else { 24. };
            transform.set_if_neq(scale.centered_icon(window, pos, size, 0., computed));
            layer.set_if_neq(ZIndex(if hovered { 7 } else { 3 }));
        } else {
            // Full-size labels have a variable width. Anchor the label itself to keep edge labels readable.
            let left = percent(pos.x * 100.);
            let top = percent(pos.y * 100.);
            if node.left != left || node.top != top {
                node.left = left;
                node.top = top;
            }
            let align = if pos.x > 0.62 {
                -92.
            } else if pos.x < 0.34 {
                -8.
            } else {
                -50.
            };
            // Labels at the right edge align inward, one line above labels near the centre.
            let height = if pos.x > 0.62 && pos.y > 0.14 {
                -210.
            } else {
                -112.
            };
            transform.set_if_neq(UiTransform::from_xy(percent(align), percent(height)));
        }
        for child in children.iter() {
            if let Ok((mut label, mut visibility, mut label_node)) = labels.get_mut(child) {
                if place.service {
                    visibility.set_if_neq(if hovered {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                    let (left, right) = if pos.x > 0.65 {
                        (Val::Auto, px(0))
                    } else {
                        (px(0), Val::Auto)
                    };
                    if (label_node.left, label_node.right) != (left, right) {
                        label_node.left = left;
                        label_node.right = right;
                    }
                }
                let v = place.name(locale);
                if label.0 != v {
                    label.0 = v.to_owned();
                }
            }
            if let Ok(mut image) = images.get_mut(child) {
                let alpha = if place.data.icon == "passage" && !cursor.cursor_over() {
                    0.90 + 0.1 * (time.elapsed_secs() * 3.).sin()
                } else {
                    1.
                };
                let color = Color::WHITE.with_alpha(alpha);
                if image.color != color {
                    image.color = color;
                }
            }
        }
    }
}
