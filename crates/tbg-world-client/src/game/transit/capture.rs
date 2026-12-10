//! Diagnostic-only screenshot hook for Ancestral Materialization (`TBG_TRANSIT_SNAP_DIR`).
//! Zero cost in normal play: the system is only registered when the environment variable is set.

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use super::{
    Tracker,
    machine::{Kind, Phase},
    observers::{Arriving, Departing},
};
use crate::game::{
    GameCatalog,
    orders::{Order, Orders},
};

#[derive(Resource)]
struct TransitCapture {
    dir: PathBuf,
    timeout_s: f32,
    auto_cross: bool,
    cross_sent: bool,
    admission: bool,
    dissolve: bool,
    materialize: bool,
    obs_depart: bool,
    obs_arrive: bool,
    wait_save: Option<f32>,
}

pub(super) fn install(app: &mut App) {
    let Some(dir) = std::env::var_os("TBG_TRANSIT_SNAP_DIR").map(PathBuf::from) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let timeout_s = std::env::var("TBG_TRANSIT_SNAP_TIMEOUT")
        .ok()
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(16.0);
    let auto_cross = std::env::var_os("TBG_TRANSIT_CROSS").is_some();
    app.insert_resource(TransitCapture {
        dir,
        timeout_s,
        auto_cross,
        cross_sent: false,
        admission: false,
        dissolve: false,
        materialize: false,
        obs_depart: false,
        obs_arrive: false,
        wait_save: None,
    })
    .add_systems(Update, run.after(super::wisps::sync));
}

fn shoot(commands: &mut Commands, dir: &std::path::Path, file: &str) {
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(dir.join(file)));
    info!("Transit capture requested: {file}");
}

#[allow(clippy::too_many_arguments)]
fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    tracker: Res<Tracker>,
    catalog: Res<GameCatalog>,
    departing: Query<&Departing>,
    arriving: Query<&Arriving>,
    mut orders: ResMut<Orders>,
    mut cap: ResMut<TransitCapture>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let m = &tracker.machine;
    if cap.auto_cross && !cap.cross_sent && now >= 2.2 && m.phase() == Phase::Idle {
        cap.cross_sent = true;
        if let Some(portal) = catalog.0.region("capital").and_then(|city| {
            city.passages()
                .iter()
                .find(|p| p.is_portal() && p.destination_region() == "ancestral-arena")
        }) {
            let trigger = portal.trigger();
            let low = trigger.min();
            let high = trigger.max();
            orders.give(Order::MoveTo(tbg_world_core::Position::new(
                low.x_cm.midpoint(high.x_cm),
                low.z_cm.midpoint(high.z_cm),
            )));
            info!("Transit capture walking into the Duel Coliseum portal");
        }
    }
    if !cap.admission
        && m.kind() == Kind::Admission
        && m.phase() == Phase::Materializing
        && m.amount() <= 0.62
    {
        cap.admission = true;
        shoot(&mut commands, &cap.dir, "admission_materialize.png");
    }
    if !cap.dissolve
        && m.kind() == Kind::Crossing
        && m.phase() == Phase::Dissolving
        && m.amount() >= 0.45
    {
        cap.dissolve = true;
        shoot(&mut commands, &cap.dir, "crossing_dissolve.png");
    }
    if !cap.materialize
        && m.kind() == Kind::Crossing
        && m.phase() == Phase::Materializing
        && m.amount() <= 0.62
    {
        cap.materialize = true;
        shoot(&mut commands, &cap.dir, "crossing_materialize.png");
        cap.wait_save = Some(now + 1.0);
    }
    if !cap.obs_depart && departing.iter().any(|d| d.clock() >= 0.35) {
        cap.obs_depart = true;
        shoot(&mut commands, &cap.dir, "observer_dissolve.png");
        cap.wait_save = Some(now + 1.0);
    }
    if !cap.obs_arrive && arriving.iter().any(|a| a.clock() >= 0.35) {
        cap.obs_arrive = true;
        shoot(&mut commands, &cap.dir, "observer_arrive.png");
        cap.wait_save = Some(now + 1.0);
    }
    if cap.wait_save.is_some_and(|until| now >= until) || now >= cap.timeout_s {
        exit.write(AppExit::Success);
    }
}
