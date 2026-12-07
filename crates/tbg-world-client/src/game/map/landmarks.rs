//! Region-defined travel pins project clickable icons and localized labels onto each chart.

use super::{
    MapScale, MapSketch, TacticalMap, fog, icons::MapIcons, in_radar_disc, layout::Sheet,
    window_bounds,
};
use crate::frontier_ui::{self, DEEP};
use crate::game::{GameCatalog, GameFrame, settings::SettingsState};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(in crate::game) struct PlacePin {
    pub scale: MapScale,
    pub index: usize,
}
#[derive(Component)]
pub(in crate::game) struct PlaceCaption;
#[derive(Component)]
pub(in crate::game) struct PlaceArt;
/// The region whose pins are on each sheet: the compact one first, then the atlas.
#[derive(Resource, Default)]
pub(in crate::game) struct PinRegion([Option<String>; 2]);

impl PinRegion {
    /// The sheet of this scale was built anew and has no pins.
    pub(super) fn forget(&mut self, scale: MapScale) {
        self.0[usize::from(scale == MapScale::Full)] = None;
    }
}

pub(in crate::game) fn populate(
    mut commands: Commands,
    sketch: Option<Res<MapSketch>>,
    mut current: ResMut<PinRegion>,
    state: Res<TacticalMap>,
    icons: Res<MapIcons>,
    sheets: Query<(Entity, &Sheet)>,
    old: Query<(Entity, &PlacePin)>,
) {
    let Some(sketch) = sketch else {
        return;
    };
    for (sheet, scale) in &sheets {
        let full = scale.0 == MapScale::Full;
        if full != state.open {
            continue;
        }
        let sketch = state.chart(&sketch);
        let last = &mut current.0[usize::from(full)];
        if last.as_deref() == Some(&sketch.region) {
            continue;
        }
        for (entity, pin) in &old {
            if pin.scale == scale.0 {
                commands.entity(entity).despawn();
            }
        }
        *last = Some(sketch.region.clone());
        for (index, place) in sketch.places.iter().enumerate() {
            let tint = place.color();
            let pin = commands
                .spawn((
                    PlacePin {
                        scale: scale.0,
                        index,
                    },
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
            commands.spawn((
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
        }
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
    let sketch = state.chart(&sketch);
    let Some(window) = window_bounds(scale, &frame, sketch, &catalog.0) else {
        return;
    };
    let fog = catalog
        .0
        .region_id(&sketch.region)
        .map(|rid| fog::FogView::from_frame(rid, sketch.bounds, frame.discovery.as_deref()));
    let locale = settings.active_locale();
    for (pin, computed, children, mut node, mut transform, cursor, mut layer) in &mut pins {
        if pin.scale != scale {
            continue;
        }
        let Some(place) = sketch.places.get(pin.index).filter(|p| {
            in_radar_disc(scale, window, p.at) && fog.as_ref().is_none_or(|f| f.is_surveyed(p.at))
        }) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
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
