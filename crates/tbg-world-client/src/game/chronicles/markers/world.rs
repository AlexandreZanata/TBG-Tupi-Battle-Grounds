//! World badges over marked NPCs (`ADR-0067` §7, P-06): a fixed pool of round glyph badges
//! projected above each marked NPC of the region, nearest first. The system runs only while marks
//! exist or a badge is still shown, and writes a node only when its value changed.

use bevy::prelude::*;

use super::{ChronicleMarks, glyph};
use crate::game::{GameFrame, i18n, scene::WorldCamera, world_dressing::Dressing};

const BADGES: usize = 8;
const SIZE_PX: f32 = 30.;
/// Height of the badge above the ground under the NPC, in metres.
const LIFT_M: f32 = 2.45;
/// Badges farther than this from the camera are hidden.
const RANGE_M: f32 = 80.;

#[derive(Component)]
pub(in crate::game) struct Badge(usize);

#[derive(Component)]
pub(in crate::game) struct BadgeGlyph;

/// Whether any badge is on screen, so the system keeps running until it hid them.
#[derive(Resource, Default)]
pub(in crate::game) struct BadgePool {
    shown: bool,
}

pub(in crate::game) fn needed(marks: Res<ChronicleMarks>, pool: Res<BadgePool>) -> bool {
    !marks.marks.is_empty() || pool.shown
}

pub(in crate::game) fn setup(mut commands: Commands, font: Res<i18n::UiFont>) {
    commands.init_resource::<BadgePool>();
    for index in 0..BADGES {
        let badge = commands
            .spawn((
                Badge(index),
                crate::game::map::GameplayHud,
                GlobalZIndex(-9),
                Node {
                    position_type: PositionType::Absolute,
                    width: px(SIZE_PX),
                    height: px(SIZE_PX),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::MAX,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.05, 0.06, 0.72)),
                BorderColor::all(Color::WHITE),
            ))
            .id();
        commands.spawn((
            BadgeGlyph,
            Text::new(""),
            i18n::ui_text_font(&font, 19.),
            TextColor(Color::WHITE),
            TextShadow {
                offset: Vec2::splat(1.),
                color: Color::srgba(0., 0., 0., 0.8),
            },
            ChildOf(badge),
        ));
    }
}

#[allow(clippy::type_complexity)]
pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    marks: Res<ChronicleMarks>,
    ground: Res<Dressing>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut pool: ResMut<BadgePool>,
    mut badges: Query<(&Badge, &mut Node, &mut BorderColor, &Children)>,
    mut glyphs: Query<(&mut Text, &mut TextColor), With<BadgeGlyph>>,
) {
    let (camera, transform) = camera.into_inner();
    let eye = transform.translation();
    let live = frame.region_id.is_some() && marks.region == frame.region_id;
    let mut shown = false;
    for (badge, mut node, mut border, children) in &mut badges {
        let placed = live
            .then(|| marks.marks.get(badge.0))
            .flatten()
            .and_then(|mark| {
                let height = ground.height_at(mark.at).unwrap_or(0.);
                let at = Vec3::new(mark.at.x, height + LIFT_M, mark.at.y);
                if at.distance(eye) > RANGE_M {
                    return None;
                }
                let screen = camera.world_to_viewport(transform, at).ok()?;
                Some((mark, screen))
            });
        let Some((mark, screen)) = placed else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let Some(look) = glyph::glyph(mark.marker) else {
            continue;
        };
        shown = true;
        let (left, top) = (
            px((screen.x - SIZE_PX * 0.5).round()),
            px((screen.y - SIZE_PX * 0.5).round()),
        );
        if node.display != Display::Flex || node.left != left || node.top != top {
            node.display = Display::Flex;
            node.left = left;
            node.top = top;
        }
        border.set_if_neq(BorderColor::all(look.color));
        for child in children.iter() {
            if let Ok((mut text, mut color)) = glyphs.get_mut(child) {
                if text.0 != look.text {
                    text.0 = look.text.to_owned();
                }
                color.set_if_neq(TextColor(look.color));
            }
        }
    }
    if pool.shown != shown {
        pool.shown = shown;
    }
}
