//! The loaded parametric family (ART-016): shape sidecar, tint mask and overlay layer array.

use bevy::{
    image::ImageLoaderSettings,
    prelude::*,
    render::render_resource::{TextureViewDescriptor, TextureViewDimension},
};

use super::sidecar::Sidecar;

/// Registry id of the canonical body every customized explorer instances.
pub const BODY_ASSET: &str = "identity_human";
const ROOT: &str = "characters/identity_human";

#[derive(Resource)]
pub struct IdentityFamily {
    pub sidecar: Handle<Sidecar>,
    pub mask: Handle<Image>,
    pub layers: Handle<Image>,
    layers_state: LayerState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayerState {
    Loading,
    /// Reinterpreted as a texture array; safe to bind.
    Array,
    /// Malformed strip: looks render without overlays rather than not at all.
    Invalid,
}

impl IdentityFamily {
    pub fn sidecar<'a>(&self, sidecars: &'a Assets<Sidecar>) -> Option<&'a Sidecar> {
        sidecars.get(&self.sidecar)
    }

    /// Sidecar parsed and layer array stacked: looks can be dressed.
    pub fn ready(&self, sidecars: &Assets<Sidecar>) -> bool {
        self.layers_state != LayerState::Loading && sidecars.contains(&self.sidecar)
    }

    /// The overlay array, once it can be bound as one.
    pub fn layer_array(&self) -> Option<Handle<Image>> {
        (self.layers_state == LayerState::Array).then(|| self.layers.clone())
    }
}

fn linear(settings: &mut ImageLoaderSettings) {
    // Masks are data, not colour: no sRGB decode.
    settings.is_srgb = false;
}

pub(super) fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(IdentityFamily {
        sidecar: server.load(format!("{ROOT}/identity.bin")),
        mask: server
            .load_builder()
            .with_settings(linear)
            .load(format!("{ROOT}/mask.png")),
        layers: server
            .load_builder()
            .with_settings(linear)
            .load(format!("{ROOT}/layers.png")),
        layers_state: LayerState::Loading,
    });
}

/// Stacks the `width × width·N` overlay strip into an `N`-layer array once it has loaded. The
/// view is forced to `D2Array` so a single-layer strip still matches the shader's binding.
pub(super) fn stack_layers(
    mut family: ResMut<IdentityFamily>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
) {
    if family.layers_state != LayerState::Loading {
        return;
    }
    if server.load_state(&family.layers).is_failed() {
        family.layers_state = LayerState::Invalid;
        return;
    }
    let Some(mut image) = images.get_mut(&family.layers) else {
        return;
    };
    let layers = image.height() / image.width().max(1);
    if layers == 0 || image.reinterpret_stacked_2d_as_array(layers).is_err() {
        warn!(
            "identity layers: {}×{} is not a square-layer strip",
            image.width(),
            image.height()
        );
        family.layers_state = LayerState::Invalid;
        return;
    }
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    family.layers_state = LayerState::Array;
}
