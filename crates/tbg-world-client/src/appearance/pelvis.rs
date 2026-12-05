//! Adapts the clips' pelvis translation to a look's body (ADR-0044 §3).
//!
//! The shared clips store the canonical pelvis height in absolute units. Joints never carry
//! scale, so a taller or longer-legged look scales that one channel instead: its feet then reach
//! the ground and its stride matches its legs.

use bevy::prelude::*;

/// On a look's pelvis joint whose standing height differs from the canonical one.
#[derive(Component, Clone, Copy, Debug)]
pub struct PelvisScale {
    pub factor: f32,
    /// What this system last wrote; an unchanged translation was not re-sampled this frame and is
    /// already scaled, so it is left alone (a pelvis no clip drives must not compound).
    pub written: Option<Vec3>,
}

pub(super) fn scale_pelvis(mut pelvises: Query<(&mut Transform, &mut PelvisScale)>) {
    for (mut transform, mut scale) in &mut pelvises {
        if scale.written == Some(transform.translation) {
            continue;
        }
        transform.translation *= scale.factor;
        scale.written = Some(transform.translation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0044_pelvis_scales_each_sample_once() {
        let mut app = App::new();
        app.add_systems(Update, scale_pelvis);
        let pelvis = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 1.0, 0.1),
                PelvisScale {
                    factor: 1.1,
                    written: None,
                },
            ))
            .id();
        app.update();
        app.update();
        let at = |app: &App| app.world().get::<Transform>(pelvis).unwrap().translation;
        // A pelvis nothing re-samples is scaled once, not every frame.
        assert!((at(&app).y - 1.1).abs() < 1e-6);
        // A new sample from the clip is scaled again.
        app.world_mut()
            .get_mut::<Transform>(pelvis)
            .unwrap()
            .translation = Vec3::new(0.0, 0.9, 0.0);
        app.update();
        assert!((at(&app).y - 0.99).abs() < 1e-6);
    }
}
