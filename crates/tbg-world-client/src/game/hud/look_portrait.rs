//! The explorer card's portrait of a custom look (ADR-0044). Legacy humans ship a pre-rendered
//! portrait; a recipe has none, so a hidden copy of the local body is rendered into an image by a
//! camera that sees only its own layer. Once the render world reports every pipeline compiled for
//! several frames, the camera sleeps and the copy is despawned; the image keeps the last frame.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use bevy::{
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PipelineCache, TextureFormat},
    },
};
use tbg_world_core::CharacterAppearance;

use crate::appearance::{AppearanceLook, BODY_ASSET, BodyMetrics, modules::ModulesDressed};
use crate::assets::{AssetId, play_animation, spawn_asset};
use crate::game::{
    GameFrame, Session,
    roster::{custom_look, is_custom},
};

/// No other camera, mesh or light uses this layer.
const LAYER: usize = 9;
/// The roster portraits' size and orthographic framing (`tools/assets/previews/roster.py`): the
/// view height in metres, the target height and the direction towards the camera.
const SIZE: UVec2 = UVec2::new(224, 256);
const VIEW_HEIGHT: f32 = 0.69;
const TARGET_HEIGHT: f32 = 1.48;
const TOWARDS_CAMERA: Vec3 = Vec3::new(0.45, 0.15, 1.0);
/// Far below any terrain, so the main camera never meets the copy before it is layered.
const STAGE: Vec3 = Vec3::new(0.0, -2000.0, 0.0);
/// Consecutive dressed frames with no pipeline compiling before the camera sleeps. Pipelines
/// compile asynchronously and the render world runs a frame behind, so one ready frame proves
/// nothing; a cold shader cache once left the portrait empty.
const READY_FRAMES: u8 = 6;
/// A pipeline that never finishes (a failed shader) must not keep the camera awake forever.
const MAX_AWAKE_SECONDS: f32 = 30.0;

/// The render world's last answer to "is any pipeline still compiling?".
#[derive(Resource, Clone, Default)]
pub(in crate::game) struct PipelinesReady(Arc<AtomicBool>);

/// The rendered portrait of the local custom look, if any.
#[derive(Resource, Default)]
pub(in crate::game) struct LookPortrait {
    image: Option<Handle<Image>>,
    worn: Option<CharacterAppearance>,
    subject: Option<Entity>,
    camera: Option<Entity>,
    ready_frames: u8,
    awake_seconds: f32,
}

impl LookPortrait {
    /// The image to show instead of a roster portrait while the local explorer wears a recipe.
    pub(in crate::game) fn shown(&self) -> Option<&Handle<Image>> {
        self.worn.and(self.image.as_ref())
    }
}

pub(in crate::game) fn install(app: &mut App) {
    let ready = PipelinesReady::default();
    app.init_resource::<LookPortrait>()
        .insert_resource(ready.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(ready)
            .add_systems(Render, report_pipelines.in_set(RenderSystems::Cleanup));
    }
}

fn report_pipelines(cache: Res<PipelineCache>, ready: Res<PipelinesReady>) {
    let idle = cache.waiting_pipelines().next().is_none();
    ready.0.store(idle, Ordering::Relaxed);
}

/// Starts, re-dresses or ends the portrait stage when the local recipe changes.
pub(in crate::game) fn stage(
    mut commands: Commands,
    frame: Res<GameFrame>,
    session: Option<Res<Session>>,
    mut images: ResMut<Assets<Image>>,
    mut portrait: ResMut<LookPortrait>,
    mut cameras: Query<&mut Camera>,
) {
    // Between regions the row or its notice is briefly missing: keep the current portrait.
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let stored = session
        .as_deref()
        .and_then(|session| session.sync.appearances().get(local.id, local.generation));
    if is_custom(local.appearance) && stored.is_none() {
        return;
    }
    let look = custom_look(local.appearance, stored);
    if look == portrait.worn {
        return;
    }
    portrait.worn = look;
    let Some(look) = look else {
        sleep(&mut commands, &mut portrait, &mut cameras);
        return;
    };
    let image = portrait
        .image
        .get_or_insert_with(|| images.add(target()))
        .clone();
    let camera = *portrait
        .camera
        .get_or_insert_with(|| spawn_camera(&mut commands, image));
    if let Ok(mut camera) = cameras.get_mut(camera) {
        camera.is_active = true;
    }
    portrait.ready_frames = 0;
    portrait.awake_seconds = 0.0;
    match portrait.subject {
        Some(subject) => {
            // The old body's marker would otherwise count ready frames before the re-dress.
            commands
                .entity(subject)
                .insert(AppearanceLook(look))
                .remove::<ModulesDressed>();
        }
        None => portrait.subject = spawn_subject(&mut commands, look),
    }
}

/// Puts every mesh of the copy, including late hair and beard modules, on the portrait layer.
pub(in crate::game) fn layer(
    mut commands: Commands,
    portrait: Res<LookPortrait>,
    children: Query<&Children>,
    unlayered: Query<(), (With<Mesh3d>, Without<RenderLayers>)>,
) {
    let Some(subject) = portrait.subject else {
        return;
    };
    for entity in children.iter_descendants(subject) {
        if unlayered.contains(entity) {
            commands.entity(entity).insert(RenderLayers::layer(LAYER));
        }
    }
}

/// Frames the dressed copy by its size, then sleeps once its pipelines have been ready for
/// [`READY_FRAMES`] frames in a row.
pub(in crate::game) fn settle(
    mut commands: Commands,
    time: Res<Time>,
    ready: Res<PipelinesReady>,
    mut portrait: ResMut<LookPortrait>,
    subjects: Query<Option<&BodyMetrics>, With<ModulesDressed>>,
    mut cameras: Query<&mut Camera>,
    mut transforms: Query<&mut Transform, With<Camera>>,
) {
    let (Some(subject), Some(camera)) = (portrait.subject, portrait.camera) else {
        return;
    };
    portrait.awake_seconds += time.delta_secs();
    let Ok(metrics) = subjects.get(subject) else {
        return;
    };
    if let Ok(mut transform) = transforms.get_mut(camera) {
        let target = STAGE + Vec3::Y * TARGET_HEIGHT * metrics.map_or(1.0, |m| m.scale);
        *transform = Transform::from_translation(target + TOWARDS_CAMERA.normalize() * 3.0)
            .looking_at(target, Vec3::Y);
    }
    portrait.ready_frames = if ready.0.load(Ordering::Relaxed) {
        portrait.ready_frames.saturating_add(1)
    } else {
        0
    };
    if portrait.ready_frames >= READY_FRAMES || portrait.awake_seconds > MAX_AWAKE_SECONDS {
        sleep(&mut commands, &mut portrait, &mut cameras);
    }
}

/// Stops rendering and drops the copy; the image keeps the last frame drawn.
fn sleep(commands: &mut Commands, portrait: &mut LookPortrait, cameras: &mut Query<&mut Camera>) {
    if let Some(subject) = portrait.subject.take() {
        commands.entity(subject).despawn();
    }
    if let Some(mut camera) = portrait.camera.and_then(|id| cameras.get_mut(id).ok()) {
        camera.is_active = false;
    }
}

fn target() -> Image {
    Image::new_target_texture(
        SIZE.x,
        SIZE.y,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    )
}

fn spawn_camera(commands: &mut Commands, image: Handle<Image>) -> Entity {
    let layer = RenderLayers::layer(LAYER);
    // A key and a fill light, as in the roster renders; only the portrait layer is lit by them.
    // At the default exposure about 3 000 lx puts skin in the mid-tones; 11 500 lx blew an ivory
    // face out to white.
    commands.spawn((
        DirectionalLight {
            illuminance: 2_400.,
            ..default()
        },
        Transform::from_translation(STAGE).looking_to(Vec3::new(-0.6, -0.5, -1.0), Vec3::Y),
        layer.clone(),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 700.,
            ..default()
        },
        Transform::from_translation(STAGE).looking_to(Vec3::new(0.8, -0.2, -0.6), Vec3::Y),
        layer.clone(),
    ));
    commands
        .spawn((
            Camera3d::default(),
            Camera {
                order: -1,
                clear_color: Color::NONE.into(),
                ..default()
            },
            // The world camera's LUT-free tonemapper: the client ships no tonemapping LUTs, and
            // the default tonemapper would draw Bevy's magenta placeholder.
            Tonemapping::AcesFitted,
            RenderTarget::Image(image.into()),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: VIEW_HEIGHT,
                },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_translation(STAGE + Vec3::new(0.0, TARGET_HEIGHT, 3.0)),
            layer,
        ))
        .id()
}

fn spawn_subject(commands: &mut Commands, look: CharacterAppearance) -> Option<Entity> {
    let entity = spawn_asset(
        commands,
        AssetId::parse(BODY_ASSET)?,
        Transform::from_translation(STAGE),
    );
    commands.entity(entity).insert(AppearanceLook(look));
    play_animation(commands, entity, "idle");
    Some(entity)
}
