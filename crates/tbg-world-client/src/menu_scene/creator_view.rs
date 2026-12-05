//! Character creator staging (ADR-0047): the portrait wears the draft recipe, turns with the
//! player's drag and frames the full body, the face or a side or back view under the same light.

use bevy::prelude::*;
use tbg_world_core::CharacterAppearance;

use super::{
    DISTANCE, Portrait,
    steed::{Ridden, Seated},
};
use crate::appearance::{AppearanceLook, BodyMetrics};

/// How the creator frames the portrait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Framing {
    #[default]
    FullBody,
    Face,
}

/// What the creator asks the stage to show. `look: None` keeps the classic roster portrait.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PortraitLook {
    pub look: Option<CharacterAppearance>,
    /// Extra turn around the vertical axis, radians (front 0, side ±π/2, back π).
    pub yaw: f32,
    /// 1 is the default distance; smaller is closer.
    pub zoom: f32,
    pub framing: Framing,
    /// ADR-0049: the starter dinosaur the explorer rides on the onboarding pages after the creator.
    pub steed: Option<super::steed::Steed>,
}

impl PortraitLook {
    pub const MIN_ZOOM: f32 = 0.55;
    pub const MAX_ZOOM: f32 = 1.35;
}

/// The portrait's resting turn: a slight three-quarter so the face reads.
pub(super) const REST_YAW: f32 = 0.20;
const FULL_HEIGHT: f32 = 1.41;
/// Face framing: eye height of the canonical body, and the camera distance.
const FACE_HEIGHT: f32 = 1.63;
const FACE_DISTANCE: f32 = 0.95;
/// Per-second approach rate of the camera towards its framing (exponential smoothing).
const EASE: f32 = 9.0;
/// A ridden dinosaur rests in a three-quarter view, so its length and the rider both read.
const MOUNTED_REST_YAW: f32 = 0.95;
/// Mounted framing: the camera's height and distance for a young starter with its rider.
const MOUNTED_HEIGHT: f32 = 1.45;
const MOUNTED_DISTANCE: f32 = 9.0;

/// Keeps the portrait's recipe in step with the draft; the runtime re-dresses on change.
pub(super) fn wear(
    view: Res<PortraitLook>,
    mut portraits: Query<(Entity, Option<&mut AppearanceLook>), With<Portrait>>,
    mut commands: Commands,
) {
    let Some(look) = view.look else {
        return;
    };
    for (entity, worn) in &mut portraits {
        match worn {
            Some(mut worn) => {
                worn.set_if_neq(AppearanceLook(look));
            }
            None => {
                commands.entity(entity).insert(AppearanceLook(look));
            }
        }
    }
}

/// Turns the portrait (or the dinosaur it rides) and eases the camera to the requested framing,
/// scaled by the body.
#[allow(clippy::type_complexity)]
pub(super) fn frame(
    time: Res<Time>,
    view: Res<PortraitLook>,
    mut portraits: Query<(&mut Transform, Option<&BodyMetrics>, Has<Seated>), With<Portrait>>,
    mut ridden: Query<&mut Transform, (With<Ridden>, Without<Portrait>)>,
    mut cameras: Query<&mut Transform, (With<Camera3d>, Without<Portrait>, Without<Ridden>)>,
) {
    let Ok((mut portrait, metrics, seated)) = portraits.single_mut() else {
        return;
    };
    let zoom = if view.zoom > 0.0 {
        view.zoom
            .clamp(PortraitLook::MIN_ZOOM, PortraitLook::MAX_ZOOM)
    } else {
        1.0
    };
    let mounted = view.steed.is_some();
    for mut steed in &mut ridden {
        steed.rotation = Quat::from_rotation_y(MOUNTED_REST_YAW + view.yaw);
    }
    if !seated {
        portrait.rotation = Quat::from_rotation_y(REST_YAW + view.yaw);
    }
    let scale = metrics.map_or(1.0, |metrics| metrics.scale);
    let target = match view.framing {
        _ if mounted => Vec3::new(0.0, MOUNTED_HEIGHT, MOUNTED_DISTANCE * zoom),
        Framing::FullBody => Vec3::new(0.0, FULL_HEIGHT * scale, DISTANCE * zoom * scale.max(0.9)),
        Framing::Face => Vec3::new(0.0, FACE_HEIGHT * scale, FACE_DISTANCE * zoom),
    };
    let blend = 1.0 - (-EASE * time.delta_secs()).exp();
    for mut camera in &mut cameras {
        camera.translation = camera.translation.lerp(target, blend);
    }
}
