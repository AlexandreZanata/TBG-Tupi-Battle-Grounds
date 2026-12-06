//! Lab selection state, keyboard control and the displayed subject instances.

use std::{collections::HashSet, f32::consts::FRAC_PI_4};

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use super::{INTERACTIVE_CEILING, LabOptions, SCENARIOS};
use crate::assets::{
    AnimationRequest, AssetCatalog, AssetId, AssetInstance, CatalogState, InstanceState,
    attach_equipment, request_lod, spawn_asset,
};
use crate::diagnostics::FrameWindow;

/// What the renderer-side world actually holds, as opposed to registry estimates.
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Observed {
    pub fps: f64,
    pub frame_ms: f64,
    pub entities: usize,
    pub triangles: usize,
    pub vertices: usize,
    pub mesh_primitives: usize,
    pub materials: usize,
    pub joints: usize,
}

#[derive(Resource)]
pub(super) struct LabState {
    pub ids: Vec<AssetId>,
    pub selected: usize,
    pub animation: usize,
    pub paused: bool,
    pub speed: f32,
    pub restart: bool,
    pub show_skeleton: bool,
    pub show_sockets: bool,
    pub show_wireframe: bool,
    pub lod: usize,
    pub instances: usize,
    pub attach_probe: bool,
    pub subjects: Vec<Entity>,
    /// Pose Lab seated subjects' mounts; despawning one takes its saddle and rider along.
    mounts: Vec<Entity>,
    /// The frozen stroke was let go (`--rest-after`).
    rested: bool,
    pub focus: Vec3,
    /// Seconds since every subject finished loading; captures wait on it.
    pub settled_seconds: f32,
    selection_started: f64,
    pub selection_ready_ms: Option<f64>,
    pub capture_requested: bool,
    pub observed: Observed,
    /// Real frame times after the subjects settled, for p50/p95/p99.
    pub frames: FrameWindow,
    synced: bool,
    dirty: bool,
}

impl LabState {
    pub fn from_options(options: &LabOptions) -> Self {
        Self {
            ids: Vec::new(),
            selected: 0,
            animation: 0,
            paused: false,
            speed: 1.0,
            restart: false,
            show_skeleton: options.show_skeleton,
            show_sockets: options.show_sockets,
            show_wireframe: options.show_wireframe,
            lod: 0,
            instances: options.instances,
            attach_probe: options.attach.is_some(),
            subjects: Vec::new(),
            mounts: Vec::new(),
            rested: false,
            focus: Vec3::ZERO,
            settled_seconds: 0.0,
            selection_started: 0.0,
            selection_ready_ms: None,
            capture_requested: false,
            observed: Observed::default(),
            frames: FrameWindow::default(),
            synced: false,
            dirty: false,
        }
    }

    pub fn selected_id(&self) -> Option<&AssetId> {
        self.ids.get(self.selected)
    }
}

/// Sorted animation state keys of the selected asset, straight from the registry.
pub(super) fn animation_states(catalog: &AssetCatalog, state: &LabState) -> Vec<String> {
    state
        .selected_id()
        .and_then(|id| catalog.entry(id))
        .map(|entry| entry.animations.keys().cloned().collect())
        .unwrap_or_default()
}

/// Fills the list from the registry once it settles; no per-asset screen exists.
pub(super) fn sync_selection(
    catalog: Res<AssetCatalog>,
    options: Res<LabOptions>,
    mut state: ResMut<LabState>,
) {
    if state.synced || *catalog.state() == CatalogState::Loading {
        return;
    }
    state.ids = catalog
        .registry()
        .map(|r| r.ids().cloned().collect())
        .unwrap_or_default();
    if let Some(wanted) = &options.asset {
        // An unregistered ID stays selectable so the placeholder path can be inspected.
        if !state.ids.contains(wanted) {
            state.ids.push(wanted.clone());
        }
        state.selected = state.ids.iter().position(|id| id == wanted).unwrap_or(0);
    }
    if let Some(wanted) = &options.animation {
        let states = animation_states(&catalog, &state);
        state.animation = states.iter().position(|name| name == wanted).unwrap_or(0);
    }
    state.synced = true;
    state.dirty = true;
}

pub(super) fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    catalog: Res<AssetCatalog>,
    mut state: ResMut<LabState>,
) {
    let count = state.ids.len().max(1);
    let states = animation_states(&catalog, &state).len().max(1);
    if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowUp) {
        let step = if keys.just_pressed(KeyCode::ArrowDown) {
            1
        } else {
            count - 1
        };
        state.selected = (state.selected + step) % count;
        state.animation = 0;
        state.lod = 0;
        state.dirty = true;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::ArrowLeft) {
        let step = if keys.just_pressed(KeyCode::ArrowRight) {
            1
        } else {
            states - 1
        };
        state.animation = (state.animation + step) % states;
    }
    if keys.just_pressed(KeyCode::Space) {
        state.paused = !state.paused;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        state.restart = true;
    }
    if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        state.speed = (state.speed * 1.25).min(4.0);
    }
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        state.speed = (state.speed / 1.25).max(0.1);
    }
    if keys.just_pressed(KeyCode::KeyK) {
        state.show_skeleton = !state.show_skeleton;
    }
    if keys.just_pressed(KeyCode::KeyO) {
        state.show_sockets = !state.show_sockets;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        state.show_wireframe = !state.show_wireframe;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        state.attach_probe = !state.attach_probe;
        state.dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyL) {
        let lods = state
            .selected_id()
            .and_then(|id| catalog.entry(id))
            .map_or(1, |e| e.lods.len());
        state.lod = (state.lod + 1) % lods.max(1);
        state.dirty = true;
    }
    if keys.just_pressed(KeyCode::KeyI) {
        // Interactive cycling stops at the ceiling; larger runs need the launch flag.
        let allowed: Vec<usize> = SCENARIOS
            .into_iter()
            .filter(|n| *n <= INTERACTIVE_CEILING)
            .collect();
        let next = allowed
            .iter()
            .position(|n| *n == state.instances)
            .map_or(0, |i| i + 1);
        state.instances = allowed[next % allowed.len()];
        state.dirty = true;
    }
    if keys.just_pressed(KeyCode::F12) {
        state.capture_requested = true;
    }
}

/// The proposed presentation mapping: 100 simulation centimeters per world unit
/// and a yaw of one eighth turn per C007 facing step about +Y (ART-011-I03).
fn simulated_pose(position_cm: (i32, i32), facing: u8) -> Transform {
    Transform::from_xyz(
        position_cm.0 as f32 / 100.0,
        0.0,
        position_cm.1 as f32 / 100.0,
    )
    .with_rotation(Quat::from_rotation_y(f32::from(facing) * FRAC_PI_4))
}

pub(super) fn respawn_subjects(
    mut commands: Commands,
    options: Res<LabOptions>,
    catalog: Res<AssetCatalog>,
    time: Res<Time<Real>>,
    mut state: ResMut<LabState>,
) {
    if !state.dirty {
        return;
    }
    state.dirty = false;
    state.settled_seconds = 0.0;
    state.selection_started = time.elapsed_secs_f64();
    state.selection_ready_ms = None;
    let mounts = std::mem::take(&mut state.mounts);
    let subjects = std::mem::take(&mut state.subjects);
    for entity in if mounts.is_empty() { subjects } else { mounts } {
        commands.entity(entity).despawn();
    }
    let Some(id) = state.selected_id().cloned() else {
        return;
    };
    let base = simulated_pose(options.position_cm, options.facing);
    if let Some(mount) = &options.mount {
        seat_subjects(&mut commands, &options, &mut state, mount, &id, base);
        return;
    }
    let side = (state.instances as f32).sqrt().ceil() as usize;
    state.focus = base.translation;
    for index in 0..state.instances {
        let spacing = options.spacing_m;
        let offset = Vec3::new((index % side) as f32, 0.0, (index / side) as f32) * spacing;
        let centered = offset - Vec3::new(1.0, 0.0, 1.0) * (side as f32 - 1.0) * spacing * 0.5;
        let transform = base.with_translation(base.translation + centered);
        let entity = spawn_asset(&mut commands, id.clone(), transform);
        super::look::wear(&mut commands, entity, options.look, index);
        super::wear::dress(&mut commands, entity, options.wear.as_ref(), index);
        if state.lod != 0 {
            request_lod(&mut commands, entity, state.lod);
        }
        state.subjects.push(entity);
    }
    if (options.hand_pose.is_some() || (options.play && !state.attach_probe))
        && !options.profile_grip
    {
        for &subject in &state.subjects {
            crate::game::lab_motion::enable_hands(&mut commands, subject);
        }
    }
    if state.attach_probe
        && let Some((socket, probe)) = attachment(&options, &catalog, &id)
    {
        if options.profile_grip || options.play {
            for &subject in &state.subjects {
                let weapon = attach_equipment(&mut commands, subject, &socket, probe.clone());
                if options.play {
                    crate::game::lab_motion::enable_play(
                        &mut commands,
                        subject,
                        weapon,
                        &probe,
                        options.animation.as_deref(),
                    );
                } else {
                    crate::game::lab_motion::enable_grip(&mut commands, subject, weapon, &probe);
                }
            }
        } else {
            attach_equipment(&mut commands, state.subjects[0], &socket, probe);
        }
    }
}

/// Pose Lab seated: every instance rides its own mount, holding the `--attach` weapon.
fn seat_subjects(
    commands: &mut Commands,
    options: &LabOptions,
    state: &mut LabState,
    mount: &AssetId,
    rider: &AssetId,
    base: Transform,
) {
    let seating = crate::game::lab_mount::Seating {
        mount,
        rider,
        weapon: options.attach.as_ref(),
        bare: options.bare_offhand,
        animation: options.animation.as_deref(),
    };
    let side = (state.instances as f32).sqrt().ceil() as usize;
    // The seated chest sits about two meters up: orbit it rather than the ground.
    state.focus = base.translation + Vec3::Y;
    for index in 0..state.instances {
        let offset =
            Vec3::new((index % side) as f32, 0.0, (index / side) as f32) * options.spacing_m;
        let at = base.with_translation(base.translation + offset);
        if let Some((mount, rider)) = crate::game::lab_mount::seat(commands, &seating, at) {
            super::look::wear(commands, rider, options.look, index);
            super::wear::dress(commands, rider, options.wear.as_ref(), index);
            state.mounts.push(mount);
            state.subjects.push(rider);
        }
    }
}

/// `--rest-after`: let go of the frozen stroke once the subjects have settled that long.
pub(super) fn rest(mut commands: Commands, options: Res<LabOptions>, mut state: ResMut<LabState>) {
    if let Some(after) = options.rest_after
        && !state.rested
        && state.settled_seconds >= after
    {
        state.rested = true;
        crate::game::lab_motion::release_stroke(&mut commands);
    }
}

/// The launch option wins; the E key attaches the orientation probe to the first socket.
fn attachment(
    options: &LabOptions,
    catalog: &AssetCatalog,
    subject: &AssetId,
) -> Option<(String, AssetId)> {
    if options.attach.is_some() {
        return options.attach.clone();
    }
    let socket = catalog.entry(subject)?.sockets.keys().next()?.clone();
    Some((socket, AssetId::parse("fixture_orientation_probe")?))
}

pub(super) fn drive_animation(
    mut commands: Commands,
    time: Res<Time<Real>>,
    catalog: Res<AssetCatalog>,
    mut state: ResMut<LabState>,
    instances: Query<&AssetInstance>,
    mut requests: Query<&mut AnimationRequest>,
    // Only the Pose Lab installs the clock and timeline; the plain lab runs without them.
    clock: Option<ResMut<crate::game::lab_motion::LabClock>>,
    timeline: Option<Res<crate::game::lab_motion::LabTimeline>>,
) {
    let settled = !state.subjects.is_empty()
        && state.subjects.iter().all(|entity| {
            instances.get(*entity).is_ok_and(|instance| {
                matches!(
                    instance.state,
                    InstanceState::Ready | InstanceState::Fallback(_)
                )
            })
        });
    if settled && state.selection_ready_ms.is_none() {
        state.selection_ready_ms =
            Some((time.elapsed_secs_f64() - state.selection_started) * 1000.0);
    }
    state.settled_seconds = if settled {
        state.settled_seconds + time.delta_secs()
    } else {
        0.0
    };
    if let Some(mut clock) = clock {
        clock.0 = state.settled_seconds;
    }
    let states = animation_states(&catalog, &state);
    let scripted = timeline.and_then(|timeline| {
        crate::game::lab_timeline::clip_at(&timeline.0, state.settled_seconds)
    });
    let Some(wanted) = scripted
        .as_ref()
        .filter(|name| states.contains(name))
        .or_else(|| states.get(state.animation))
    else {
        return;
    };
    for entity in &state.subjects {
        match requests.get_mut(*entity) {
            Ok(mut request) => {
                if request.state != *wanted {
                    request.state = wanted.clone();
                }
                request.speed = state.speed;
                request.paused = state.paused;
                request.restart |= state.restart;
            }
            Err(_) => {
                commands
                    .entity(*entity)
                    .insert(AnimationRequest::looping(wanted));
            }
        }
    }
    state.restart = false;
}

pub(super) fn measure(
    mut state: ResMut<LabState>,
    time: Res<Time<Real>>,
    diagnostics: Res<DiagnosticsStore>,
    options: Res<LabOptions>,
    children: Query<&Children>,
    meshes: Res<Assets<Mesh>>,
    rendered: Query<(
        &Mesh3d,
        Option<&MeshMaterial3d<StandardMaterial>>,
        Option<&MeshMaterial3d<crate::appearance::SkinMaterial>>,
    )>,
    skinned: Query<&SkinnedMesh>,
) {
    let smoothed = |path| {
        diagnostics
            .get(path)
            .and_then(|d| d.smoothed())
            .unwrap_or(0.0)
    };
    if state.settled_seconds > 0.0 {
        state.frames.push(time.delta_secs() * 1000.0);
    } else {
        state.frames.clear();
    }
    // A scripted performance capture needs one inventory at the end. Traversing
    // every joint each frame would benchmark the inspector as part of the crowd.
    if options.profile_grip
        && options.hide_panel
        && state.settled_seconds < options.capture_after_seconds
    {
        return;
    }
    let mut observed = Observed {
        fps: smoothed(&FrameTimeDiagnosticsPlugin::FPS),
        frame_ms: smoothed(&FrameTimeDiagnosticsPlugin::FRAME_TIME),
        ..default()
    };
    let mut materials = HashSet::new();
    let mut joints = HashSet::new();
    for root in &state.subjects {
        for entity in std::iter::once(*root).chain(children.iter_descendants(*root)) {
            observed.entities += 1;
            if let Ok(skin) = skinned.get(entity) {
                joints.extend(skin.joints.iter().copied());
            }
            if let Ok((mesh, material, skin)) = rendered.get(entity) {
                if let Some(material) = material {
                    materials.insert(material.0.id().untyped());
                }
                if let Some(skin) = skin {
                    materials.insert(skin.0.id().untyped());
                }
                if let Some(mesh) = meshes.get(&mesh.0) {
                    observed.mesh_primitives += 1;
                    observed.vertices += mesh.count_vertices();
                    observed.triangles +=
                        mesh.indices().map_or(mesh.count_vertices(), |i| i.len()) / 3;
                }
            }
        }
    }
    observed.materials = materials.len();
    observed.joints = joints.len();
    state.observed = observed;
}
