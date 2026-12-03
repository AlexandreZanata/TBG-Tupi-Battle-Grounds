//! Render one catalog-driven, animated mount to an isolated stable UI texture.

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    render::render_resource::TextureFormat,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};

use super::{StableUiState, ledger};
use crate::{
    assets::{AssetCatalog, AssetInstance, AttachedTo, InstanceState, play_animation, spawn_asset},
    game::{GameCatalog, GameFrame, catalog, riders::MountStyleTarget},
};

const WIDTH: u32 = 420;
const HEIGHT: u32 = 280;
pub(super) const ASPECT: f32 = WIDTH as f32 / HEIGHT as f32;
const LAYER: usize = 7;
const ORIGIN: Vec3 = Vec3::new(0.0, -360.0, 0.0);

#[derive(Component)]
pub(super) struct PreviewArea;

#[derive(Component)]
pub(in crate::game) struct PreviewCamera;

#[derive(Component)]
pub(in crate::game) struct PreviewSubject;

pub(super) fn camera(commands: &mut Commands, images: &mut Assets<Image>) -> Handle<Image> {
    let image = images.add(Image::new_target_texture(
        WIDTH,
        HEIGHT,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    ));
    commands.spawn((
        PreviewCamera,
        Camera3d::default(),
        Camera {
            is_active: false,
            order: -1,
            clear_color: Color::srgb(0.065, 0.043, 0.031).into(),
            ..default()
        },
        RenderTarget::Image(image.clone().into()),
        Tonemapping::Linear,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: 0.60,
            near: 0.05,
            far: 80.0,
            ..default()
        }),
        RenderLayers::layer(LAYER),
        orbit_transform(0.74, 0.23, 5.3, 1.0),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.88, 0.74),
            illuminance: 2400.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.78, -0.9, 0.0)),
        RenderLayers::layer(LAYER),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.70, 0.82, 1.0),
            illuminance: 1250.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 1.95, -0.64, 0.0)),
        RenderLayers::layer(LAYER),
    ));
    image
}

pub(in crate::game) struct PreviewState {
    shown: Option<(Entity, u16)>,
    loading: Option<(Entity, u16)>,
    yaw: f32,
    pitch: f32,
    distance: f32,
    dragging: bool,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            shown: None,
            loading: None,
            yaw: 0.74,
            pitch: 0.23,
            distance: 5.3,
            dragging: false,
        }
    }
}

impl PreviewState {
    fn retire(&mut self, commands: &mut Commands) {
        for (entity, _) in self.shown.take().into_iter().chain(self.loading.take()) {
            commands.entity(entity).try_despawn();
        }
        self.dragging = false;
    }

    fn update_orbit(
        &mut self,
        hover: bool,
        focused: bool,
        buttons: &ButtonInput<MouseButton>,
        motion: &AccumulatedMouseMotion,
        scroll: &AccumulatedMouseScroll,
    ) {
        if buttons.just_pressed(MouseButton::Left) {
            self.dragging = hover && focused;
        }
        self.dragging &= focused && buttons.pressed(MouseButton::Left);
        if self.dragging {
            self.yaw -= motion.delta.x * 0.008;
            self.pitch = (self.pitch + motion.delta.y * 0.007).clamp(-0.14, 1.04);
        }
        if hover && focused {
            let steps = match scroll.unit {
                MouseScrollUnit::Line => scroll.delta.y,
                MouseScrollUnit::Pixel => scroll.delta.y / 48.0,
            };
            self.distance = (self.distance * (-0.13 * steps).exp()).clamp(3.0, 12.0);
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct PreviewInput<'w, 's> {
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    area: Query<'w, 's, &'static RelativeCursorPosition, With<PreviewArea>>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn present(
    mut commands: Commands,
    stable: Res<StableUiState>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    assets: Res<AssetCatalog>,
    mut instances: Query<(&AssetInstance, &mut MountStyleTarget)>,
    mut camera: Single<(&mut Camera, &mut Transform), With<PreviewCamera>>,
    mut preview: Local<PreviewState>,
    input: PreviewInput,
) {
    let Some((content_ref, scale)) = stable
        .inspected
        .filter(|_| stable.open && stable.in_zone)
        .and_then(|key| ledger::preview_form(&frame, &catalog, key))
    else {
        camera.0.is_active = false;
        preview.retire(&mut commands);
        return;
    };

    preview.update_orbit(
        input
            .area
            .single()
            .is_ok_and(RelativeCursorPosition::cursor_over),
        input.window.single().is_ok_and(|window| window.focused),
        &input.buttons,
        &input.motion,
        &input.scroll,
    );
    let camera_scale = preview.shown.map_or(scale, |(_, shown)| {
        catalog::presentation_scale(&catalog.0, shown)
    });
    camera.0.is_active = true;
    *camera.1 = orbit_transform(preview.yaw, preview.pitch, preview.distance, camera_scale);
    prepare_subject(
        &mut commands,
        &mut preview,
        &catalog,
        &assets,
        content_ref,
        scale,
        &stable,
    );
    stage_subject(&mut commands, &mut preview, &mut instances, &stable);
}

fn prepare_subject(
    commands: &mut Commands,
    preview: &mut PreviewState,
    catalog: &GameCatalog,
    assets: &AssetCatalog,
    content_ref: u16,
    scale: f32,
    stable: &StableUiState,
) {
    if let Some((entity, _)) = preview.loading.filter(|(_, loaded)| *loaded != content_ref) {
        commands.entity(entity).try_despawn();
        preview.loading = None;
    }
    if preview.shown.is_some_and(|(_, shown)| shown == content_ref) || preview.loading.is_some() {
        return;
    }
    let Some(asset) = catalog
        .0
        .definition_id(content_ref)
        .and_then(|definition| assets.registry()?.presenting("mount", definition.key))
    else {
        return;
    };
    let entity = spawn_asset(
        commands,
        asset.clone(),
        Transform::from_translation(ORIGIN).with_scale(Vec3::splat(scale)),
    );
    commands.entity(entity).insert((
        PreviewSubject,
        Visibility::Hidden,
        RenderLayers::layer(LAYER),
        MountStyleTarget {
            content_ref,
            style: stable.preview_style(),
        },
    ));
    play_animation(commands, entity, "idle");
    preview.loading = Some((entity, content_ref));
}

fn stage_subject(
    commands: &mut Commands,
    preview: &mut PreviewState,
    instances: &mut Query<(&AssetInstance, &mut MountStyleTarget)>,
    stable: &StableUiState,
) {
    if let Some((entity, content_ref)) = preview.loading
        && instances.get(entity).is_ok_and(|(instance, _)| {
            !matches!(
                instance.state,
                InstanceState::Loading | InstanceState::Spawning
            )
        })
    {
        if let Some((previous, _)) = preview.shown.replace((entity, content_ref)) {
            commands.entity(previous).try_despawn();
        }
        preview.loading = None;
        commands.entity(entity).insert(Visibility::Inherited);
    }
    if let Some((entity, _)) = preview.loading.or(preview.shown)
        && let Ok((_, mut current)) = instances.get_mut(entity)
    {
        let style = stable.preview_style();
        if current.style != style {
            current.style = style;
        }
    }
}

fn orbit_transform(yaw: f32, pitch: f32, distance: f32, scale: f32) -> Transform {
    let target = ORIGIN + Vec3::Y * (0.97 * scale);
    let offset = Quat::from_euler(EulerRot::YXZ, yaw, -pitch, 0.0) * Vec3::Z * (distance * scale);
    Transform::from_translation(target + offset).looking_at(target, Vec3::Y)
}

/// Imported GLB children and late saddle attachments need explicit render layers.
pub(in crate::game) fn layer_preview(
    mut commands: Commands,
    roots: Query<Entity, With<PreviewSubject>>,
    attachments: Query<(Entity, &AttachedTo)>,
    hierarchy: Query<&Children>,
    meshes: Query<Entity, (With<Mesh3d>, Without<RenderLayers>)>,
) {
    if roots.is_empty() {
        return;
    }
    let attached = attachments
        .iter()
        .filter(|(_, attachment)| roots.contains(attachment.owner));
    for root in roots.iter().chain(attached.map(|(entity, _)| entity)) {
        for entity in std::iter::once(root).chain(hierarchy.iter_descendants(root)) {
            if meshes.contains(entity) {
                commands.entity(entity).insert(RenderLayers::layer(LAYER));
            }
        }
    }
}
