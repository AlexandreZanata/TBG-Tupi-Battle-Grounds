//! Runs the frame's schedules of many small systems in order on their own thread (ADR-0059).
//!
//! Bevy's default executor hands every system to a task-pool thread and is woken again when
//! the system ends. The game's main world runs about 170 systems a frame and its render world
//! about 120 more before the render graph, and nearly all of them take a few microseconds. A
//! frame therefore waited on thread wake-ups for longer than its systems ran, and waited
//! longest whenever the other world or another process kept the pool busy: the update's 99th
//! percentile was more than twice its median with nothing happening in the game. In order on
//! the calling thread the same systems finish sooner and far more evenly.
//!
//! Only system dispatch changes. Systems that iterate in parallel still use the task pool,
//! and the render graph still records its passes in parallel.

use bevy::{
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    render::{ExtractSchedule, Render, RenderApp},
};

/// Diagnostic switch: any value keeps Bevy's multithreaded executor, to compare the two.
const KEEP_MULTITHREADED: &str = "TBG_MULTITHREADED_SCHEDULES";

/// Call after every plugin has added its schedules and before the app runs.
pub(super) fn install(app: &mut App) {
    if std::env::var_os(KEEP_MULTITHREADED).is_some() {
        info!("Schedules keep the multithreaded executor");
        return;
    }
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    // The graph schedules that `Render` runs keep the parallel executor.
    let mut schedules = render.world_mut().resource_mut::<Schedules>();
    if let Some(schedule) = schedules.get_mut(ExtractSchedule) {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    if let Some(schedule) = schedules.get_mut(Render) {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
}

#[cfg(test)]
mod tests {
    use std::thread::{self, ThreadId};

    use bevy::prelude::*;

    #[derive(Default, Resource)]
    struct Ran(Vec<ThreadId>);

    fn note(mut ran: ResMut<Ran>) {
        ran.0.push(thread::current().id());
    }

    #[test]
    fn frame_systems_run_in_order_on_the_calling_thread() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Ran>()
            .add_systems(First, note)
            .add_systems(PreUpdate, note)
            .add_systems(FixedUpdate, note)
            .add_systems(Update, (note, note).chain())
            .add_systems(PostUpdate, note)
            .add_systems(Last, note);
        super::install(&mut app);
        for _ in 0..20 {
            app.update();
        }
        let ran = &app.world().resource::<Ran>().0;
        assert!(ran.len() >= 120, "systems ran {} times", ran.len());
        assert!(ran.iter().all(|id| *id == thread::current().id()));
    }
}
