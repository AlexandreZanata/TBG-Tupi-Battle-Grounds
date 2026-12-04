//! Profile-only deterministic still capture (`--profile-still FILE`) for pixel comparisons.
//!
//! Once the profile recording starts, at the next frame whose count is a multiple of
//! [`PHASE_FRAMES`], the client stops polling and publishing network frames, moves virtual
//! time to a fixed instant and pauses it, pins every skeletal animation and resets TAA
//! history. It saves [`SHOTS`] screenshots [`SETTLE_FRAMES`] apart, each with a state dump,
//! and stays frozen until the profile exits.
//!
//! Every shot lands on the same TAA and noise phase of one frozen world, so shots of one
//! process should match and a runtime switch can be compared within one world. Measured
//! residual between settled shots: about 0.01% of pixels, at most 9 levels, a fixed set
//! that does not decay (GPU-side instance order is the suspected source). Separate
//! processes differ far more, because the dev server rolls a new character and moves its
//! wildlife on its own clock.
// The browser build only uses the network run conditions.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    diagnostic::FrameCount,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::profile::ProfileRun;

/// TAA jitter and SSAO noise repeat within this many frames, so freezing on a multiple
/// starts every capture from the same phase.
const PHASE_FRAMES: u32 = 64;
/// Frozen frames before each screenshot: TAA history converges on the still scene. A
/// multiple of [`PHASE_FRAMES`], so every shot shares the first one's phase.
const SETTLE_FRAMES: u32 = 128;
const SHOTS: u32 = 3;
/// Fixed virtual instant, later than any capture's real elapsed time so fades complete.
const FROZEN_SECONDS: u64 = 3_600;
const ANIMATION_SECONDS: f32 = 0.5;

#[derive(Resource)]
pub(super) struct Still {
    out: PathBuf,
    frozen_at: Option<u32>,
    shots: u32,
    states: u32,
}

pub(super) fn install(app: &mut App, out: PathBuf) {
    app.insert_resource(Still {
        out,
        frozen_at: None,
        shots: 0,
        states: 0,
    })
    .add_systems(Last, (step, write_state).chain());
}

/// Run condition for network frame publishing: false once the still is frozen.
pub(super) fn live(still: Option<Res<Still>>) -> bool {
    still.is_none_or(|still| still.frozen_at.is_none())
}

fn step(
    mut commands: Commands,
    frames: Res<FrameCount>,
    real: Res<Time<Real>>,
    run: Res<ProfileRun>,
    mut still: ResMut<Still>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut players: Query<&mut AnimationPlayer>,
    mut antialiasing: Query<&mut TemporalAntiAliasing>,
) {
    match still.frozen_at {
        None => {
            if run.recording(real.elapsed_secs()).is_none() || frames.0 % PHASE_FRAMES != 0 {
                return;
            }
            still.frozen_at = Some(frames.0);
            let mut frozen = Time::<Virtual>::default();
            frozen.advance_to(Duration::from_secs(FROZEN_SECONDS));
            frozen.pause();
            *virtual_time = frozen;
            for mut player in &mut players {
                for (_, animation) in player.playing_animations_mut() {
                    animation.seek_to(ANIMATION_SECONDS);
                }
            }
            for mut taa in &mut antialiasing {
                taa.reset = true;
            }
            info!("Still capture frozen at frame {}", frames.0);
        }
        Some(at) if still.shots < SHOTS && frames.0 >= at + SETTLE_FRAMES * (still.shots + 1) => {
            still.shots += 1;
            let out = shot_path(&still.out, still.shots);
            info!(
                "Still capture {} requested at frame {}",
                still.shots, frames.0
            );
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(out));
        }
        Some(_) => {}
    }
}

/// Exclusive so the dump can reflect every component of the frame the screenshot shows.
fn write_state(world: &mut World) {
    let Some(still) = world.get_resource::<Still>() else {
        return;
    };
    if still.states == still.shots {
        return;
    }
    let shot = still.shots;
    let path = shot_path(&still.out, shot).with_extension("state.txt");
    world.resource_mut::<Still>().states = shot;
    super::still_state::write(world, &path);
}

/// The first shot keeps the requested name; later ones add `-2`, `-3` before the extension.
fn shot_path(out: &Path, shot: u32) -> PathBuf {
    if shot <= 1 {
        return out.to_path_buf();
    }
    let stem = out.file_stem().unwrap_or_default().to_string_lossy();
    let extension = out.extension().unwrap_or_default().to_string_lossy();
    out.with_file_name(format!("{stem}-{shot}.{extension}"))
}
