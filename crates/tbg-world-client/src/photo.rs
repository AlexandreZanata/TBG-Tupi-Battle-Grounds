//! Photo mode: F10 hides the whole interface so the world can be captured clean, and F10
//! again brings it back exactly as it was.
//!
//! Root UI nodes are pointed at an inactive camera instead of being hidden one by one, so no
//! panel's own visibility state is touched and nothing needs restoring but the target.

use bevy::{prelude::*, ui::UiTargetCamera, window::PrimaryWindow};

/// The inactive camera the interface is sent to while photo mode is on.
#[derive(Resource, Default)]
pub struct PhotoMode(Option<Entity>);

impl PhotoMode {
    /// Turns photo mode on for automated stills; a no-op when it already is.
    pub fn engage(&mut self, commands: &mut Commands) {
        if self.0.is_none() {
            self.0 = Some(commands.spawn((Camera2d, inactive())).id());
        }
    }
}

fn inactive() -> Camera {
    Camera {
        is_active: false,
        ..default()
    }
}

/// A root node photo mode retargeted (others may carry their own camera target).
#[derive(Component)]
pub struct Retargeted;

pub fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut mode: ResMut<PhotoMode>,
    mut commands: Commands,
    retargeted: Query<Entity, With<Retargeted>>,
) {
    if !window.focused || !keys.just_pressed(KeyCode::F10) {
        return;
    }
    match mode.0.take() {
        Some(camera) => {
            commands.entity(camera).despawn();
            for node in &retargeted {
                commands
                    .entity(node)
                    .remove::<(UiTargetCamera, Retargeted)>();
            }
        }
        None => mode.engage(&mut commands),
    }
}

/// While photo mode is on, every root node (including ones spawned meanwhile) renders to the
/// inactive camera.
pub fn hide_roots(
    mode: Res<PhotoMode>,
    mut commands: Commands,
    roots: Query<Entity, (With<Node>, Without<ChildOf>, Without<UiTargetCamera>)>,
) {
    let Some(camera) = mode.0 else {
        return;
    };
    for node in &roots {
        commands
            .entity(node)
            .insert((UiTargetCamera(camera), Retargeted));
    }
}
