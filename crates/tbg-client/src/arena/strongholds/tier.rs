//! Stronghold tier and branch add-ons (T1 and T2 Walls/Arms) and growth transitions.

use super::super::painted;
use super::common::{StrongholdBranch, StrongholdKind};
use crate::art::{mesh::Shape::*, palette::*};
use bevy::prelude::*;

#[derive(Component)]
#[allow(dead_code)]
pub struct TierAddon {
    pub min_tier: u8,
    pub branch: StrongholdBranch,
}

#[derive(Component)]
pub struct GrowthTransition {
    pub elapsed: f32,
    pub duration: f32,
    pub target_scale: Vec3,
}

pub fn addon_mesh(_kind: StrongholdKind, tier: u8, branch: StrongholdBranch) -> Option<Mesh> {
    if tier == 0 {
        return None;
    }

    match (branch, tier) {
        (StrongholdBranch::Walls, 1) => {
            // T1 Walls: Reinforced buttress ring and thicker plinth
            let mut parts = vec![
                (Cyl(1.15, 0.15), STONE, Transform::from_xyz(0.0, 0.075, 0.0)),
                (
                    Ring(0.03, 1.16, 360.0),
                    ROCK,
                    Transform::from_xyz(0.0, 0.15, 0.0),
                ),
            ];
            for a in 0..4 {
                let angle = a as f32 * std::f32::consts::FRAC_PI_2;
                parts.push((
                    Box(0.24, 0.65, 0.24),
                    ROCK,
                    Transform::from_xyz(angle.cos() * 1.05, 0.35, angle.sin() * 1.05),
                ));
            }
            Some(painted(parts))
        }
        (StrongholdBranch::Walls, 2) => {
            // T2 Walls: Outer curtain-wall segments with crenellations
            let mut parts = vec![(Cyl(1.22, 0.20), ROCK, Transform::from_xyz(0.0, 0.10, 0.0))];
            for a in 0..8 {
                let angle = a as f32 / 8.0 * std::f32::consts::TAU;
                parts.push((
                    Box(0.22, 0.45, 0.12),
                    STONE,
                    Transform::from_xyz(angle.cos() * 1.15, 0.40, angle.sin() * 1.15)
                        .with_rotation(Quat::from_rotation_y(-angle)),
                ));
            }
            Some(painted(parts))
        }
        (StrongholdBranch::Arms, 1) => {
            // T1 Arms: Reinforced turret mounting brackets & bolt rack
            let parts = vec![
                (
                    Box(0.85, 0.10, 0.14),
                    IRON,
                    Transform::from_xyz(0.0, 2.05, 0.0),
                ),
                (
                    Box(0.14, 0.10, 0.85),
                    IRON,
                    Transform::from_xyz(0.0, 2.05, 0.0),
                ),
                (Cyl(0.08, 0.15), BRASS, Transform::from_xyz(0.0, 2.15, 0.0)),
            ];
            Some(painted(parts))
        }
        (StrongholdBranch::Arms, 2) => {
            // T2 Arms: Heavy double-limb siege war-engine mount & oversized muzzle collar
            let parts = vec![
                (
                    Box(1.10, 0.12, 0.16),
                    IRON,
                    Transform::from_xyz(0.0, 2.15, 0.0),
                ),
                (
                    Ring(0.035, 0.22, 360.0),
                    BRASS,
                    Transform::from_xyz(0.0, 2.30, 0.45),
                ),
                (
                    Cyl(0.10, 0.35),
                    BRASS,
                    Transform::from_xyz(0.0, 2.20, -0.20),
                ),
            ];
            Some(painted(parts))
        }
        _ => None,
    }
}

/// Updates ease-out-back growth transition on stronghold upgrade.
pub fn update_transitions(
    mut commands: Commands,
    time: Res<Time>,
    mut transitions: Query<(Entity, &mut GrowthTransition, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (e, mut growth, mut t) in &mut transitions {
        growth.elapsed += dt;
        let progress = (growth.elapsed / growth.duration).clamp(0.0, 1.0);
        // Ease-out-back (overshoots slightly then settles)
        let c1 = 1.70158f32;
        let c3 = c1 + 1.0;
        let p = progress - 1.0;
        let factor = 1.0 + c3 * p.powi(3) + c1 * p.powi(2);

        t.scale = growth.target_scale * factor.clamp(0.01, 1.15);

        if growth.elapsed >= growth.duration {
            t.scale = growth.target_scale;
            commands.entity(e).remove::<GrowthTransition>();
        }
    }
}
