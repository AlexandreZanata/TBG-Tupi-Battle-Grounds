//! Chronicles quest marks and the Ancestral Trail on the minimap and tactical map (`ADR-0067` §7,
//! P-06): pooled glyph badges over marked NPCs and small blue dots along the trail, on the chart
//! of the region the explorer stands in. Runs only while marks exist or some are still shown.

use super::{MapScale, MapSketch, TacticalMap, layout::Sheet, window_bounds};
use crate::game::{
    GameCatalog, GameFrame,
    chronicles::markers::{ChronicleMarks, glyph},
    i18n,
};
use bevy::prelude::*;

const MARK_PX: f32 = 18.;
const DOT_PX: f32 = 5.;
const TRAIL_BLUE: Color = Color::srgba(0.36, 0.72, 1.0, 0.92);

#[derive(Component)]
pub(in crate::game) struct QuestMark;

#[derive(Component)]
pub(in crate::game) struct TrailDot;

/// The pooled nodes of each scale; the atlas despawns with the map and its nodes go with it.
#[derive(Default)]
pub(in crate::game) struct Pools {
    marks: [Vec<Entity>; 2],
    dots: [Vec<Entity>; 2],
}

pub(in crate::game) fn needed(marks: Res<ChronicleMarks>) -> bool {
    marks.any() || marks.map_shown
}

fn spawn_mark(commands: &mut Commands, parent: Entity, font: &i18n::UiFont) -> Entity {
    let id = commands
        .spawn((
            QuestMark,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(MARK_PX),
                height: px(MARK_PX),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            UiTransform::IDENTITY,
            BackgroundColor(Color::srgba(0.04, 0.04, 0.05, 0.82)),
            BorderColor::all(Color::WHITE),
            ZIndex(14),
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        Text::new(""),
        i18n::ui_text_font(font, 12.),
        TextColor(Color::WHITE),
        ChildOf(id),
    ));
    id
}

fn spawn_dot(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            TrailDot,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(DOT_PX),
                height: px(DOT_PX),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            UiTransform::IDENTITY,
            BackgroundColor(TRAIL_BLUE),
            ZIndex(2),
            ChildOf(parent),
        ))
        .id()
}

fn hide(node: &mut Mut<Node>) {
    if node.display != Display::None {
        node.display = Display::None;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn draw(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    state: Res<TacticalMap>,
    sketch: Option<Res<MapSketch>>,
    font: Res<i18n::UiFont>,
    mut marks: ResMut<ChronicleMarks>,
    mut pool: Local<Pools>,
    sheets: Query<(Entity, &Sheet)>,
    mut nodes: Query<
        (&mut Node, &mut UiTransform, &ComputedNode),
        Or<(With<QuestMark>, With<TrailDot>)>,
    >,
    mut borders: Query<(&mut BorderColor, &Children), With<QuestMark>>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
) {
    let scale = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let active = usize::from(state.open);
    let pools = &mut *pool;
    for ids in pools.marks.iter_mut().chain(pools.dots.iter_mut()) {
        ids.retain(|id| nodes.contains(*id));
    }
    let (mut used_marks, mut used_dots) = (0, 0);
    let view = sketch.as_deref().and_then(|sketch| {
        let shown = state.chart(sketch);
        let here = catalog.0.region_id(&shown.region) == frame.region_id
            && marks.region == frame.region_id;
        let window = window_bounds(scale, &frame, shown, &catalog.0).filter(|_| here)?;
        let parent = sheets.iter().find(|(_, s)| s.0 == scale)?.0;
        Some((window, parent))
    });
    if let Some((window, parent)) = view {
        for dot in marks.trail.iter().filter(|p| window.contains(**p)) {
            if used_dots == pool.dots[active].len() {
                let id = spawn_dot(&mut commands, parent);
                pool.dots[active].push(id);
            }
            let id = pool.dots[active][used_dots];
            used_dots += 1;
            if let Ok((mut node, mut transform, computed)) = nodes.get_mut(id) {
                if node.display != Display::Flex {
                    node.display = Display::Flex;
                }
                let at = (*dot - window.min) / window.size();
                transform.set_if_neq(scale.centered_icon(window, at, DOT_PX, 0., computed));
            }
        }
        for mark in marks.marks.iter().filter(|m| window.contains(m.at)) {
            let Some(look) = glyph::glyph(mark.marker) else {
                continue;
            };
            if used_marks == pool.marks[active].len() {
                let id = spawn_mark(&mut commands, parent, &font);
                pool.marks[active].push(id);
            }
            let id = pool.marks[active][used_marks];
            used_marks += 1;
            if let Ok((mut node, mut transform, computed)) = nodes.get_mut(id) {
                if node.display != Display::Flex {
                    node.display = Display::Flex;
                }
                let at = (mark.at - window.min) / window.size();
                transform.set_if_neq(scale.centered_icon(window, at, MARK_PX, 0., computed));
            }
            if let Ok((mut border, children)) = borders.get_mut(id) {
                border.set_if_neq(BorderColor::all(look.color));
                for child in children.iter() {
                    if let Ok((mut text, mut color)) = texts.get_mut(child) {
                        if text.0 != look.text {
                            text.0 = look.text.to_owned();
                        }
                        color.set_if_neq(TextColor(look.color));
                    }
                }
            }
        }
    }
    for (index, ids) in pool.marks.iter().enumerate() {
        let keep = if index == active { used_marks } else { 0 };
        for id in &ids[keep..] {
            if let Ok((mut node, ..)) = nodes.get_mut(*id) {
                hide(&mut node);
            }
        }
    }
    for (index, ids) in pool.dots.iter().enumerate() {
        let keep = if index == active { used_dots } else { 0 };
        for id in &ids[keep..] {
            if let Ok((mut node, ..)) = nodes.get_mut(*id) {
                hide(&mut node);
            }
        }
    }
    let shown = used_marks + used_dots > 0;
    if marks.map_shown != shown {
        marks.map_shown = shown;
    }
}
