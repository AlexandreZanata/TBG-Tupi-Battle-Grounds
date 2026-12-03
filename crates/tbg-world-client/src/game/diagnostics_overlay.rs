//! Optional F8 Diagnostic Lab overlay (MOTION12): visualizes live colliders, sockets,
//! stirrups, IK chains, aim rays, projectile origin, stride phase, and animation timings.
//! Disabled by default during normal play so gameplay visuals stay 100% uncluttered.

use std::f32::consts::FRAC_PI_2;

use bevy::{prelude::*, window::PrimaryWindow};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::{
    GameCatalog, GameFrame,
    avatar::{AvatarState, AvatarTarget},
    catalog::footprint,
    ik::{MotionPerfStats, RiderIkState},
    locomotion::Locomotion,
    riders::{AimTracker, Equipped},
    scene::Pooled,
};
use crate::assets::{AimBones, ResolvedSockets};

#[derive(Resource, Default)]
pub(super) struct DiagnosticLab {
    pub enabled: bool,
}

#[derive(Component)]
pub(super) struct DiagnosticLabel;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<DiagnosticLab>();
    commands.spawn((
        DiagnosticLabel,
        crate::game::map::GameplayHud,
        Text::new(""),
        TextFont::from_font_size(11.5),
        TextColor(Color::srgb(0.68, 0.96, 0.84)),
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            top: px(306),
            width: px(238),
            padding: UiRect::axes(px(9), px(6)),
            border: UiRect::all(px(1.0)),
            border_radius: BorderRadius::all(px(5)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.07, 0.09, 0.88)),
        BorderColor::all(Color::srgba(0.32, 0.72, 0.62, 0.72)),
    ));
}

pub(super) fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut lab: ResMut<DiagnosticLab>,
) {
    let focused = window.single().is_ok_and(|w| w.focused);
    if focused && keys.just_pressed(KeyCode::F8) {
        lab.enabled = !lab.enabled;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    lab: Res<DiagnosticLab>,
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    perf: Res<MotionPerfStats>,
    mut gizmos: Gizmos,
    avatars: Query<
        (
            &AvatarTarget,
            &AvatarState,
            &Locomotion,
            Option<&Equipped>,
            Option<&ResolvedSockets>,
        ),
        Without<Pooled>,
    >,
    riders: Query<(&AimBones, &RiderIkState, &AimTracker)>,
    sockets_q: Query<&ResolvedSockets>,
    globals: Query<&GlobalTransform>,
    mut label: Single<(&mut Text, &mut Node), With<DiagnosticLabel>>,
) {
    let (ref mut text, ref mut node) = *label;
    if !lab.enabled {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    }
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }

    if let Some(region) = frame.region_id.and_then(|id| catalog.0.region_by_id(id)) {
        for passage in region.passages() {
            let area = super::world_layout::rect(passage.trigger());
            let a = Vec3::new(area.min.x, 0.14, area.min.y);
            let b = Vec3::new(area.max.x, 0.14, area.min.y);
            let c = Vec3::new(area.max.x, 0.14, area.max.y);
            let d = Vec3::new(area.min.x, 0.14, area.max.y);
            gizmos.linestrip([a, b, c, d, a], Color::srgb(0.24, 0.85, 0.93));
        }
    }

    // 1. Draw authoritative horizontal Space Blocking collision rings for every visible entity.
    let mut local_phase = 0.0_f32;
    let mut local_speed = 0.0_f32;
    for entity in &frame.entities {
        let radius_m = footprint(&catalog.0, entity.content_ref).unwrap_or(35) as f32 * 0.01;
        let center = Vec3::new(entity.draw_x_cm * 0.01, 0.06, entity.draw_z_cm * 0.01);
        let kind = catalog.0.definition_id(entity.content_ref).map(|d| d.kind);
        let color = if entity.local {
            Color::srgb(0.25, 0.96, 0.86)
        } else if entity.life == EntityLife::Parked {
            Color::srgb(0.98, 0.78, 0.25)
        } else if kind == Some(DefinitionKind::Creature) {
            Color::srgb(0.96, 0.36, 0.28)
        } else {
            Color::srgb(0.45, 0.84, 1.0)
        };
        gizmos.circle(
            Isometry3d::new(center, Quat::from_rotation_x(FRAC_PI_2)),
            radius_m,
            color,
        );
    }

    // 2. Draw sockets (saddle, rider, projectile_origin) and aim rays.
    for (target, state, locomotion, equipped, sockets) in &avatars {
        if target.local {
            local_phase = locomotion.stride_phase();
            local_speed = state.speed;
        }
        if let Some(sockets) = sockets {
            for (name, &node_ent) in &sockets.entities {
                if let Ok(g) = globals.get(node_ent) {
                    let color = match name.as_str() {
                        "saddle" => Color::srgb(1.0, 0.65, 0.15),
                        "rider" | "seat" => Color::srgb(0.35, 0.95, 0.45),
                        _ => Color::srgb(0.7, 0.7, 0.9),
                    };
                    gizmos.cross(Isometry3d::from_translation(g.translation()), 0.08, color);
                }
            }
        }
        if let Some(weapon) = equipped.and_then(|eq| eq.active_weapon())
            && let Ok(ws) = sockets_q.get(weapon)
            && let Some(&muzzle_ent) = ws.entities.get("projectile_origin")
            && let Ok(muzzle_g) = globals.get(muzzle_ent)
        {
            let mpos = muzzle_g.translation();
            gizmos.sphere(
                Isometry3d::from_translation(mpos),
                0.045,
                Color::srgb(1.0, 0.28, 0.20),
            );
            if let Some(aim) = target.aim_at {
                gizmos.line(mpos, aim, Color::srgba(1.0, 0.32, 0.20, 0.85));
            }
        }
    }

    // 3. Draw Two-Bone Leg IK chains, live stirrup targets, and Off-Hand Weapon IK chain!
    for (bones, ik, _aim) in &riders {
        let pos = |e: Entity| globals.get(e).ok().map(GlobalTransform::translation);
        if let (Some(hl), Some(kl), Some(fl)) =
            (pos(bones.thigh_l), pos(bones.shin_l), pos(bones.foot_l))
        {
            gizmos.line(hl, kl, Color::srgb(0.25, 0.92, 1.0));
            gizmos.line(kl, fl, Color::srgb(0.25, 0.92, 1.0));
        }
        if let (Some(hr), Some(kr), Some(fr)) =
            (pos(bones.thigh_r), pos(bones.shin_r), pos(bones.foot_r))
        {
            gizmos.line(hr, kr, Color::srgb(0.25, 0.92, 1.0));
            gizmos.line(kr, fr, Color::srgb(0.25, 0.92, 1.0));
        }
        if let Some(sl) = ik.debug_stirrup_l {
            gizmos.sphere(
                Isometry3d::from_translation(sl),
                0.04,
                Color::srgb(0.98, 0.88, 0.20),
            );
        }
        if let Some(sr) = ik.debug_stirrup_r {
            gizmos.sphere(
                Isometry3d::from_translation(sr),
                0.04,
                Color::srgb(0.98, 0.88, 0.20),
            );
        }
        if let Some(gl) = ik.debug_grip_l {
            gizmos.sphere(
                Isometry3d::from_translation(gl),
                0.035,
                Color::srgb(0.96, 0.38, 0.92),
            );
            if let (Some(ua), Some(fa), Some(ha)) = (
                pos(bones.upperarm_l),
                pos(bones.forearm_l),
                pos(bones.hand_l),
            ) {
                gizmos.line(ua, fa, Color::srgb(0.96, 0.38, 0.92));
                gizmos.line(fa, ha, Color::srgb(0.96, 0.38, 0.92));
            }
        }
    }

    let fps = 1.0 / time.delta_secs().max(0.0001);
    text.0 = format!(
        "[F8] MOTION LAB | {fps:.0} FPS\n\
         Stride {local_phase:.2} ({local_speed:.2} m/s)\n\
         IK: {}us (L{} H{}) | Aim: {}us | Sec: {}us\n\
         LOD Local:{} Near:{} Mid:{} Far:{}",
        perf.ik_us,
        perf.active_leg_ik,
        perf.active_hand_ik,
        perf.aim_us,
        perf.secondary_us,
        perf.lod_local,
        perf.lod_near,
        perf.lod_mid,
        perf.lod_far,
    );
}
