//! The explorer card's portrait of a custom look (ADR-0047). Legacy humans ship a pre-rendered
//! portrait; a recipe has none, so a hidden copy of the local body is rendered into an image by a
//! camera that sees only its own layer. Once the render world reports every pipeline compiled for
//! several frames, the camera sleeps and the copy is despawned; the image keeps the last frame.
//! The equipment screen's whole-body figure (ADR-0056) is a second stage on its own layer.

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

use crate::appearance::{AppearanceLook, Attire, BODY_ASSET, BodyMetrics, modules::ModulesDressed};
use crate::assets::{AssetId, play_animation, spawn_asset};
use crate::game::{
    GameFrame, Session,
    roster::{custom_look, is_custom},
};

/// No other camera, mesh or light uses these layers.
const LAYER: usize = 9;
const FIGURE_LAYER: usize = 10;
/// The roster portraits' size and orthographic framing (`tools/assets/previews/roster.py`): the
/// view height in metres, the target height and the direction towards the camera.
const HEAD: Framing = Framing {
    layer: LAYER,
    size: UVec2::new(224, 256),
    view_height: 0.69,
    target_height: 1.48,
    // Far below any terrain, so the main camera never meets the copy before it is layered.
    stage: Vec3::new(0.0, -2000.0, 0.0),
};
/// ADR-0056: the equipment screen's whole figure, head to boots, beside the head stage.
const FIGURE: Framing = Framing {
    layer: FIGURE_LAYER,
    size: UVec2::new(300, 520),
    view_height: 2.1,
    target_height: 0.93,
    stage: Vec3::new(40.0, -2000.0, 0.0),
};
const TOWARDS_CAMERA: Vec3 = Vec3::new(0.45, 0.15, 1.0);
/// Consecutive dressed frames with no pipeline compiling before the camera sleeps. Pipelines
/// compile asynchronously and the render world runs a frame behind, so one ready frame proves
/// nothing; a cold shader cache once left the portrait empty.
const READY_FRAMES: u8 = 6;
/// A pipeline that never finishes (a failed shader) must not keep the camera awake forever.
const MAX_AWAKE_SECONDS: f32 = 30.0;

/// What a stage dresses its copy in: a recipe and the pieces worn over it.
pub(in crate::game) type Dress = (CharacterAppearance, Attire);

/// Where a stage stands and how its camera frames the copy.
struct Framing {
    layer: usize,
    size: UVec2,
    view_height: f32,
    target_height: f32,
    stage: Vec3,
}

/// One hidden copy of the local body, its camera and the image it renders into.
struct Stage {
    framing: &'static Framing,
    image: Option<Handle<Image>>,
    worn: Option<Dress>,
    subject: Option<Entity>,
    camera: Option<Entity>,
    ready_frames: u8,
    awake_seconds: f32,
}

impl Stage {
    const fn new(framing: &'static Framing) -> Self {
        Self {
            framing,
            image: None,
            worn: None,
            subject: None,
            camera: None,
            ready_frames: 0,
            awake_seconds: 0.0,
        }
    }

    fn shown(&self) -> Option<&Handle<Image>> {
        self.worn.and(self.image.as_ref())
    }

    /// Starts, re-dresses or ends the stage when the dress changes.
    fn dress(
        &mut self,
        commands: &mut Commands,
        images: &mut Assets<Image>,
        cameras: &mut Query<&mut Camera>,
        dress: Option<Dress>,
    ) {
        if dress == self.worn {
            return;
        }
        self.worn = dress;
        let Some((look, attire)) = dress else {
            self.sleep(commands, cameras);
            return;
        };
        let framing = self.framing;
        let image = self
            .image
            .get_or_insert_with(|| images.add(target(framing.size)))
            .clone();
        let camera = *self
            .camera
            .get_or_insert_with(|| spawn_camera(commands, image, framing));
        if let Ok(mut camera) = cameras.get_mut(camera) {
            camera.is_active = true;
        }
        self.ready_frames = 0;
        self.awake_seconds = 0.0;
        match self.subject {
            Some(subject) => {
                // The old body's marker would otherwise count ready frames before the re-dress.
                commands
                    .entity(subject)
                    .insert((AppearanceLook(look), attire))
                    .remove::<ModulesDressed>();
            }
            None => self.subject = spawn_subject(commands, (look, attire), framing.stage),
        }
    }

    /// Puts every mesh of the copy, including late hair, beard and wear modules, on its layer.
    fn layer(
        &self,
        commands: &mut Commands,
        children: &Query<&Children>,
        unlayered: &Query<(), (With<Mesh3d>, Without<RenderLayers>)>,
    ) {
        let Some(subject) = self.subject else {
            return;
        };
        for entity in children.iter_descendants(subject) {
            if unlayered.contains(entity) {
                commands
                    .entity(entity)
                    .insert(RenderLayers::layer(self.framing.layer));
            }
        }
    }

    /// Frames the dressed copy by its size, then sleeps once its pipelines have been ready for
    /// [`READY_FRAMES`] frames in a row.
    fn settle(
        &mut self,
        commands: &mut Commands,
        (seconds, ready): (f32, bool),
        views: &mut Views,
    ) {
        let (Some(subject), Some(camera)) = (self.subject, self.camera) else {
            return;
        };
        self.awake_seconds += seconds;
        let Ok(metrics) = views.subjects.get(subject) else {
            return;
        };
        if let Ok(mut transform) = views.transforms.get_mut(camera) {
            let height = self.framing.target_height * metrics.map_or(1.0, |m| m.scale);
            let target = self.framing.stage + Vec3::Y * height;
            *transform = Transform::from_translation(target + TOWARDS_CAMERA.normalize() * 3.0)
                .looking_at(target, Vec3::Y);
        }
        self.ready_frames = if ready {
            self.ready_frames.saturating_add(1)
        } else {
            0
        };
        if self.ready_frames >= READY_FRAMES || self.awake_seconds > MAX_AWAKE_SECONDS {
            self.sleep(commands, &mut views.cameras);
        }
    }

    /// Stops rendering and drops the copy; the image keeps the last frame drawn.
    fn sleep(&mut self, commands: &mut Commands, cameras: &mut Query<&mut Camera>) {
        if let Some(subject) = self.subject.take() {
            commands.entity(subject).despawn();
        }
        if let Some(mut camera) = self.camera.and_then(|id| cameras.get_mut(id).ok()) {
            camera.is_active = false;
        }
    }
}

/// The render world's last answer to "is any pipeline still compiling?".
#[derive(Resource, Clone, Default)]
pub(in crate::game) struct PipelinesReady(Arc<AtomicBool>);

/// The rendered portrait of the local custom look, if any.
#[derive(Resource)]
pub(in crate::game) struct LookPortrait(Stage);

impl Default for LookPortrait {
    fn default() -> Self {
        Self(Stage::new(&HEAD))
    }
}

impl LookPortrait {
    /// The image to show instead of a roster portrait while the local explorer wears a recipe.
    pub(in crate::game) fn shown(&self) -> Option<&Handle<Image>> {
        self.0.shown()
    }
}

/// ADR-0056: the local explorer head to boots, in the dress a panel asks for (the equipment
/// screen's outfit, or that outfit with a piece under consideration). Rendered only while a
/// panel wants it, and only until the dress is drawn.
#[derive(Resource)]
pub(in crate::game) struct Figure {
    stage: Stage,
    wanted: Option<Dress>,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            stage: Stage::new(&FIGURE),
            wanted: None,
        }
    }
}

impl Figure {
    /// Ask for the figure in `dress`; `None` lets the stage go.
    pub(in crate::game) fn want(&mut self, dress: Option<Dress>) {
        if self.wanted != dress {
            self.wanted = dress;
        }
    }

    /// The image of the dress last asked for, once it is staged.
    pub(in crate::game) fn shown(&self) -> Option<&Handle<Image>> {
        self.stage.shown()
    }
}

pub(in crate::game) fn install(app: &mut App) {
    let ready = PipelinesReady::default();
    app.init_resource::<LookPortrait>()
        .init_resource::<Figure>()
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

/// Starts, re-dresses or ends the stages when the local recipe or the wanted figure changes.
pub(in crate::game) fn stage(
    mut commands: Commands,
    frame: Res<GameFrame>,
    session: Option<Res<Session>>,
    mut images: ResMut<Assets<Image>>,
    mut portrait: ResMut<LookPortrait>,
    mut figure: ResMut<Figure>,
    mut cameras: Query<&mut Camera>,
) {
    let wanted = figure.wanted;
    figure
        .stage
        .dress(&mut commands, &mut images, &mut cameras, wanted);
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
    // The identity card shows the face the recipe made, never a helmet over it.
    portrait.0.dress(
        &mut commands,
        &mut images,
        &mut cameras,
        look.map(|look| (look, Attire::default())),
    );
}

/// Puts every mesh of each copy on its stage's layer.
pub(in crate::game) fn layer(
    mut commands: Commands,
    portrait: Res<LookPortrait>,
    figure: Res<Figure>,
    children: Query<&Children>,
    unlayered: Query<(), (With<Mesh3d>, Without<RenderLayers>)>,
) {
    portrait.0.layer(&mut commands, &children, &unlayered);
    figure.stage.layer(&mut commands, &children, &unlayered);
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct Views<'w, 's> {
    subjects: Query<'w, 's, Option<&'static BodyMetrics>, With<ModulesDressed>>,
    cameras: Query<'w, 's, &'static mut Camera>,
    transforms: Query<'w, 's, &'static mut Transform, With<Camera>>,
}

/// Frames each dressed copy and lets its camera sleep once drawn.
pub(in crate::game) fn settle(
    mut commands: Commands,
    time: Res<Time>,
    ready: Res<PipelinesReady>,
    mut portrait: ResMut<LookPortrait>,
    mut figure: ResMut<Figure>,
    mut views: Views,
) {
    let tick = (time.delta_secs(), ready.0.load(Ordering::Relaxed));
    portrait.0.settle(&mut commands, tick, &mut views);
    figure.stage.settle(&mut commands, tick, &mut views);
}

fn target(size: UVec2) -> Image {
    Image::new_target_texture(
        size.x,
        size.y,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    )
}

fn spawn_camera(commands: &mut Commands, image: Handle<Image>, framing: &Framing) -> Entity {
    let layer = RenderLayers::layer(framing.layer);
    // A key and a fill light, as in the roster renders; only the portrait layer is lit by them.
    // At the default exposure about 3 000 lx puts skin in the mid-tones; 11 500 lx blew an ivory
    // face out to white.
    commands.spawn((
        DirectionalLight {
            illuminance: 2_400.,
            ..default()
        },
        Transform::from_translation(framing.stage).looking_to(Vec3::new(-0.6, -0.5, -1.0), Vec3::Y),
        layer.clone(),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 700.,
            ..default()
        },
        Transform::from_translation(framing.stage).looking_to(Vec3::new(0.8, -0.2, -0.6), Vec3::Y),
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
                    viewport_height: framing.view_height,
                },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_translation(framing.stage + Vec3::new(0.0, framing.target_height, 3.0)),
            layer,
        ))
        .id()
}

fn spawn_subject(commands: &mut Commands, (look, attire): Dress, at: Vec3) -> Option<Entity> {
    let entity = spawn_asset(
        commands,
        AssetId::parse(BODY_ASSET)?,
        Transform::from_translation(at),
    );
    commands
        .entity(entity)
        .insert((AppearanceLook(look), attire));
    play_animation(commands, entity, "idle");
    Some(entity)
}
