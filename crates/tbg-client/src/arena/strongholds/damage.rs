//! Stronghold piece damage states (3 HP levels), hit shake, and collapse on destruction.

use bevy::prelude::*;
use tbg_core::content::STRONGHOLD_HP;

#[derive(Component)]
pub struct StrongholdPiece {
    pub own: bool,
    pub hide_below: f32,
    #[allow(dead_code)]
    pub original_y: f32,
}

#[derive(Component, Default)]
#[allow(dead_code)]
pub struct StrongholdShake {
    pub elapsed: f32,
    pub duration: f32,
    pub amplitude: f32,
}

impl StrongholdShake {
    #[allow(dead_code)]
    pub fn new(duration: f32, amplitude: f32) -> Self {
        Self {
            elapsed: 0.0,
            duration,
            amplitude,
        }
    }
}

#[derive(Component, Default)]
#[allow(dead_code)]
pub struct StrongholdCollapse {
    pub elapsed: f32,
    pub duration: f32,
}

/// Updates piece visibility from authoritative HP fraction and handles hit shake.
pub fn update_damage(
    mut commands: Commands,
    time: Res<Time>,
    view: Option<Res<crate::sync::LatestView>>,
    mut pieces: Query<(Entity, &StrongholdPiece, &mut Visibility)>,
    mut shakes: Query<(Entity, &mut StrongholdShake, &mut Transform)>,
) {
    let dt = time.delta_secs();

    // Update piece visibility based on HP fraction
    if crate::config::url_param("gallery").is_none() {
        if let Some(view) = view.and_then(|v| v.0.clone()) {
            let me = view.you.index();
            let hp = [view.stronghold_hp[me], view.stronghold_hp[1 - me]]
                .map(|h| h as f32 / STRONGHOLD_HP as f32);

            for (_e, piece, mut vis) in &mut pieces {
                let fraction = if piece.own { hp[0] } else { hp[1] };
                let target_vis = if fraction > piece.hide_below {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *vis != target_vis {
                    *vis = target_vis;
                }
            }
        }
    }

    // Update hit shake
    for (e, mut shake, mut t) in &mut shakes {
        shake.elapsed += dt;
        if shake.elapsed >= shake.duration {
            t.translation.x = 0.0;
            t.translation.z = 0.0;
            commands.entity(e).remove::<StrongholdShake>();
        } else {
            let decay = 1.0 - (shake.elapsed / shake.duration);
            let offset = (shake.elapsed * 45.0).sin() * shake.amplitude * decay;
            t.translation.x = offset;
        }
    }
}
