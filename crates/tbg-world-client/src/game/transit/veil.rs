//! Subtle peripheral portal vignette in first person and discrete region-load cover (ADR-0061).
//!
//! Third person keeps the world in full view throughout dissolution and materialization so the
//! explorer watches the blue energy core enter and exit the gateway without a full-screen fade.
//! First person frames the screen perimeter with moderate blue energy while leaving the centre
//! unobstructed. Both are spawned when they show and despawned when they do not (performance
//! rule F8): outside a crossing the interface tree holds none of their nodes.

use bevy::{prelude::*, ui::FocusPolicy};

use super::{
    Tracker, dissolve,
    machine::{Machine, Phase},
};
use crate::game::camera_mode::Look;

/// Maximum opacity of the discrete waiting tint when a region baseline is still arriving.
const LOAD_COVER: f32 = 0.52;
/// Wait briefly in `AwaitingDestination` before showing a subtle loading tint so fast crossings
/// never flash a full-screen fade at all.
const AWAIT_COVER_DELAY_S: f32 = 0.18;
/// Peak opacity of the feathered peripheral cyan glow in first-person transit.
const FIRST_PERSON_RIM_ALPHA: f32 = 0.22;
/// Below this opacity a layer is not worth its nodes.
const SHOWN: f32 = 0.002;
/// Two concentric feathered border bands: inset and vertical thickness (percent of the screen
/// height), horizontal thickness (percent of its width) and weight. The centre stays clear.
const BANDS: [(f32, f32, f32, f32); 2] = [(0.0, 3.0, 2.2, 1.00), (3.0, 4.5, 3.2, 0.36)];

/// The full-screen waiting tint.
#[derive(Component)]
pub(super) struct Cover;

/// The root of the first-person rim; its children are the bands.
#[derive(Component)]
pub(super) struct Rim;

#[derive(Component)]
pub(super) struct RimBand(f32);

fn fill() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn spawn_cover(commands: &mut Commands, color: Color) {
    commands.spawn((
        Cover,
        Name::new("Ancestral transit loading cover"),
        GlobalZIndex(-20),
        FocusPolicy::Pass,
        fill(),
        BackgroundColor(color),
    ));
}

fn spawn_rim(commands: &mut Commands, color: impl Fn(f32) -> Color) {
    let rim = commands
        .spawn((
            Rim,
            Name::new("First-person ancestral peripheral energy"),
            GlobalZIndex(-19),
            FocusPolicy::Pass,
            fill(),
        ))
        .id();
    for (inset_y, thick_y, thick_x, weight) in BANDS {
        let inset_x = inset_y * 0.72;
        let mid_h = 100.0 - 2.0 * (inset_y + thick_y);
        let top_w = 100.0 - 2.0 * inset_x;
        let side = |node: Node| Node {
            position_type: PositionType::Absolute,
            top: percent(inset_y + thick_y),
            width: percent(thick_x),
            height: percent(mid_h),
            ..node
        };
        let span = |node: Node| Node {
            position_type: PositionType::Absolute,
            left: percent(inset_x),
            width: percent(top_w),
            height: percent(thick_y),
            ..node
        };
        let edges = [
            span(Node {
                top: percent(inset_y),
                ..default()
            }),
            span(Node {
                bottom: percent(inset_y),
                ..default()
            }),
            side(Node {
                left: percent(inset_x),
                ..default()
            }),
            side(Node {
                right: percent(inset_x),
                ..default()
            }),
        ];
        for node in edges {
            commands.spawn((
                RimBand(weight),
                FocusPolicy::Pass,
                node,
                BackgroundColor(color(weight)),
                ChildOf(rim),
            ));
        }
    }
}

/// Opacity of the discrete loading cover (never shown during Dissolving or Materializing).
pub(super) fn cover_opacity(machine: &Machine, awaiting_baseline: bool) -> f32 {
    if awaiting_baseline {
        return LOAD_COVER;
    }
    match machine.phase() {
        Phase::AwaitingDestination => {
            ((machine.clock() - AWAIT_COVER_DELAY_S) / 0.35).clamp(0.0, 1.0) * LOAD_COVER
        }
        _ => 0.0,
    }
}

/// Moderate peripheral cyan pulse for first-person transit (never covers the centre of the view).
pub(super) fn peripheral_opacity(machine: &Machine, first_person: bool) -> f32 {
    if !first_person {
        return 0.0;
    }
    let strength = match machine.phase() {
        Phase::Preparing => machine.charge() * 0.45,
        Phase::Dissolving | Phase::Materializing | Phase::Aborted => (machine.amount()
            * std::f32::consts::PI)
            .sin()
            .max(machine.amount() * 0.65),
        Phase::AwaitingDestination => 0.85,
        Phase::Idle | Phase::Complete => 0.0,
    };
    strength.clamp(0.0, 1.0) * FIRST_PERSON_RIM_ALPHA
}

/// Run condition of [`update`]: a crossing or admission is in flight, or a layer is still up.
pub(super) fn owed(tracker: Res<Tracker>, shown: Query<(), Or<(With<Cover>, With<Rim>)>>) -> bool {
    tracker.in_flight() || !shown.is_empty()
}

pub(super) fn update(
    mut commands: Commands,
    tracker: Res<Tracker>,
    look: Res<Look>,
    mut cover: Query<(Entity, &mut BackgroundColor), (With<Cover>, Without<RimBand>)>,
    rim: Query<Entity, With<Rim>>,
    mut bands: Query<(&RimBand, &mut BackgroundColor), Without<Cover>>,
) {
    let opacity = cover_opacity(&tracker.machine, tracker.cover);
    let deep = dissolve::deep(tracker.palette);
    let tint = Color::srgba(deep.x * 0.45, deep.y * 0.55, deep.z * 0.65, opacity);
    match (cover.iter_mut().next(), opacity > SHOWN) {
        (Some((_, mut color)), true) => {
            color.set_if_neq(BackgroundColor(tint));
        }
        (Some((entity, _)), false) => commands.entity(entity).despawn(),
        (None, true) => spawn_cover(&mut commands, tint),
        (None, false) => {}
    }

    let glow = peripheral_opacity(&tracker.machine, look.first);
    let bright = dissolve::bright(tracker.palette);
    let band =
        |weight: f32| Color::srgba(bright.x * 0.72, bright.y * 0.92, bright.z, glow * weight);
    match (rim.iter().next(), glow > SHOWN) {
        (Some(_), true) => {
            for (layer, mut color) in &mut bands {
                color.set_if_neq(BackgroundColor(band(layer.0)));
            }
        }
        (Some(entity), false) => commands.entity(entity).despawn(),
        (None, true) => spawn_rim(&mut commands, band),
        (None, false) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ClientStatus, transit::machine::Observed};
    use tbg_world_protocol::TransferPhase;

    #[test]
    fn dissolving_and_materializing_never_cover_the_screen_with_an_opaque_fade() {
        let mut m = Machine::default();
        let mut o = Observed {
            status: ClientStatus::Active,
            notice: Some((TransferPhase::Pending, 2, 1)),
            arrival: None,
            local_in_scene: true,
            local_ready: true,
        };
        m.step(&o, 0.05);
        assert_eq!(cover_opacity(&m, false), 0.0);
        for _ in 0..40 {
            m.step(&o, 1.0 / 60.0);
        }
        assert_eq!(m.phase(), Phase::Dissolving);
        assert_eq!(
            cover_opacity(&m, false),
            0.0,
            "third person keeps the dissolving silhouette completely visible"
        );
        // First person shows moderate peripheral rim without blocking centre vision.
        let rim = peripheral_opacity(&m, true);
        assert!(rim > 0.05 && rim <= FIRST_PERSON_RIM_ALPHA, "rim={rim}");
        assert_eq!(peripheral_opacity(&m, false), 0.0);
        o.notice = None;
        for _ in 0..30 {
            m.step(&o, 1.0 / 60.0);
        }
        assert_eq!(m.phase(), Phase::AwaitingDestination);
        assert_eq!(
            cover_opacity(&m, false),
            0.0,
            "fast local swaps do not flash a screen cover"
        );
    }

    #[test]
    fn the_rim_bands_leave_the_centre_of_the_view_clear() {
        for (inset_y, thick_y, thick_x, weight) in BANDS {
            assert!(inset_y + thick_y <= 8.0 && thick_x <= 4.0);
            assert!(weight > 0.0 && weight <= 1.0);
        }
    }
}
