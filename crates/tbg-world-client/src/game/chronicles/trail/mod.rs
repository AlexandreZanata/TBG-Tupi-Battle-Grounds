//! The Ancestral Trail (`ADR-0067` §7): blue footprints from the explorer to the tracked quest's
//! next point, local only and never replicated. The goal is re-aimed when the tracked quest, its
//! progress or the region change; the path is re-planned off-thread when the explorer leaves a
//! 2.5 m bucket; the pooled prints are rewritten only when the path or the style change.

pub(in crate::game) mod footprints;
mod render;
pub(in crate::game) mod route;
pub(in crate::game) mod target;

use std::sync::Arc;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::PrimaryWindow,
};
use tbg_world_core::{Position, RegionId, navigation::NavGrid};

use super::{
    catalog::catalog, markers::ChronicleMarks, npcs::NpcDirectory, prefs::TrailMode,
    state::Chronicles,
};
use crate::game::{
    GameCatalog, GameFrame, interfaces::InterfaceFocus, lawless_ui::LawlessUiState,
    settings::SettingsState, world_dressing::Dressing,
};
use target::Goal;

/// The explorer re-plans after moving out of a bucket this wide, in centimetres.
const BUCKET_CM: i32 = 250;

/// Where the tracked quest leads, for the trail and the HUD tracker.
#[derive(Resource, Default)]
pub(in crate::game) struct TrailGoal {
    pub goal: Option<Goal>,
    /// The point to walk to inside the explorer's region, in metres.
    pub hop: Option<Vec2>,
    /// The goal lies in another region: the hop is a passage.
    pub crossing: bool,
    aimed: Option<(u32, Option<RegionId>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PlanKey {
    hop: Position,
    region: RegionId,
    bucket: (i32, i32),
}

#[derive(Resource, Default)]
pub(in crate::game) struct TrailPlanner {
    task: Option<Task<route::Planned>>,
    asked: Option<PlanKey>,
    grid: Option<Arc<NavGrid>>,
    path: Vec<Vec2>,
    /// The path or the style changed since the prints were laid.
    dirty: bool,
    laid: Option<(TrailMode, u16, bool)>,
    pool: render::PrintPool,
}

fn local_position(frame: &GameFrame) -> Option<Position> {
    frame
        .entities
        .iter()
        .find(|e| e.local)
        .map(|e| Position::new(e.draw_x_cm.round() as i32, e.draw_z_cm.round() as i32))
}

/// The trail key switches the trail off and back to the last style.
pub(super) fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    focus: Res<InterfaceFocus>,
    lawless: Res<LawlessUiState>,
    mut settings: ResMut<SettingsState>,
) {
    let key = settings.chronicles.trail_key.code();
    if !keys.just_pressed(key) || !window.focused || focus.open || lawless.typing() {
        return;
    }
    settings.chronicles.toggle_trail();
    crate::game::settings::storage::save(&settings);
}

pub(super) fn aiming(journal: Res<Chronicles>, goal: Res<TrailGoal>) -> bool {
    journal.tracked.is_some() || goal.goal.is_some()
}

/// Re-aim when the tracked quest, its progress or the region change.
pub(super) fn aim(
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    journal: Res<Chronicles>,
    npcs: Res<NpcDirectory>,
    mut aim: ResMut<TrailGoal>,
) {
    let key = Some((journal.tracked_epoch, frame.region_id));
    if aim.aimed == key {
        return;
    }
    let here = frame
        .region_id
        .and_then(|id| game.0.region_by_id(id))
        .map(|r| r.key().to_owned());
    let goal = journal
        .tracked
        .as_deref()
        .and_then(|id| catalog().quest(id))
        .zip(here.as_deref())
        .and_then(|(quest, here)| {
            target::goal(
                quest,
                journal.state(&quest.id),
                journal.row(&quest.id),
                &game.0,
                &npcs,
                here,
            )
        });
    let hop = goal
        .as_ref()
        .zip(here.as_deref())
        .and_then(|(goal, here)| route::hop(&game.0, here, goal));
    let aim = &mut *aim;
    aim.crossing = goal
        .as_ref()
        .zip(here.as_deref())
        .is_some_and(|(g, h)| g.region != h);
    aim.goal = goal;
    aim.hop = hop.map(|p| Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01);
    aim.aimed = key;
}

pub(super) fn active(
    settings: Res<SettingsState>,
    goal: Res<TrailGoal>,
    planner: Res<TrailPlanner>,
) -> bool {
    (settings.chronicles.trail != TrailMode::Off && goal.hop.is_some())
        || planner.task.is_some()
        || planner.pool.shown()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    settings: Res<SettingsState>,
    goal: Res<TrailGoal>,
    ground: Res<Dressing>,
    mut planner: ResMut<TrailPlanner>,
    mut marks: ResMut<ChronicleMarks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut prints: Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<render::FootPrint>,
    >,
) {
    let planner = &mut *planner;
    let prefs = &settings.chronicles;
    let on = prefs.trail != TrailMode::Off;
    // Collect a finished plan.
    if let Some(task) = planner.task.as_mut()
        && let Some(done) = check_ready(task)
    {
        planner.task = None;
        planner.grid = done.grid;
        let current = frame
            .region_id
            .and_then(|id| game.0.region_by_id(id))
            .is_some_and(|r| r.key() == done.region);
        planner.path = if current { done.path } else { Vec::new() };
        planner.dirty = true;
    }
    // Ask for a new plan when the hop, the region or the explorer's bucket changed.
    let key = on
        .then(|| {
            let hop = goal.hop?;
            let at = local_position(&frame)?;
            Some(PlanKey {
                hop: Position::new((hop.x * 100.).round() as i32, (hop.y * 100.).round() as i32),
                region: frame.region_id?,
                bucket: (at.x_cm.div_euclid(BUCKET_CM), at.z_cm.div_euclid(BUCKET_CM)),
            })
        })
        .flatten();
    if key.is_none() && !planner.path.is_empty() {
        planner.path.clear();
        planner.asked = None;
        planner.dirty = true;
    }
    if let Some(key) = key
        && planner.asked != Some(key)
        && planner.task.is_none()
        && let Some(region) = game.0.region_by_id(key.region)
        && let Some(from) = local_position(&frame)
    {
        planner.asked = Some(key);
        let request = route::Request {
            catalog: game.0.clone(),
            region: region.key().to_owned(),
            from,
            to: key.hop,
            grid: planner.grid.clone(),
        };
        planner.task = Some(AsyncComputeTaskPool::get().spawn(async move { route::plan(request) }));
    }
    let style = Some((prefs.trail, prefs.trail_length_m, prefs.trail_on_map));
    if !planner.dirty && planner.laid == style {
        return;
    }
    planner.dirty = false;
    planner.laid = style;
    let laid = if on {
        footprints::place(&planner.path, f32::from(prefs.trail_length_m), render::POOL)
    } else {
        Vec::new()
    };
    render::apply(
        &mut commands,
        &mut planner.pool,
        &mut meshes,
        &mut materials,
        &ground,
        &laid,
        prefs.trail,
        &mut prints,
    );
    let dots: Vec<Vec2> = if prefs.trail_on_map {
        laid.iter().step_by(2).map(|p| p.at).collect()
    } else {
        Vec::new()
    };
    if marks.trail != dots {
        marks.trail = dots;
    }
}
