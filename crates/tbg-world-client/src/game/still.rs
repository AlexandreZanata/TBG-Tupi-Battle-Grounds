//! Profile-only deterministic still capture (`--profile-still FILE`) for pixel comparisons.
//!
//! Once the profile recording starts, at the next frame whose count is a multiple of
//! [`PHASE_FRAMES`], the client stops publishing network frames, moves virtual time to a
//! fixed instant and pauses it, pins every skeletal animation and resets TAA history. It
//! saves one screenshot [`SETTLE_FRAMES`] later and stays frozen until the profile exits.
//! With the climate preview pinned (`TBG_CLIMATE_PREVIEW`), two builds captured this way
//! can be compared pixel by pixel; one build captured twice gives the noise floor.
//! The step runs after the frame counter advances. Left unordered, a build whose systems
//! sorted differently froze one frame off the jitter phase, and half of the pixels differed
//! by one to three levels between builds that draw the same picture.
// The browser build only uses the publishing run condition.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::{path::PathBuf, time::Duration};

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    diagnostic::{FrameCount, update_frame_count},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::profile::ProfileRun;

/// TAA jitter and SSAO noise repeat within this many frames, so freezing on a multiple
/// starts every capture from the same phase.
const PHASE_FRAMES: u32 = 64;
/// Frozen frames before the screenshot: TAA history converges on the still scene.
const SETTLE_FRAMES: u32 = 128;
/// Fixed virtual instant, later than any capture's real elapsed time so fades complete.
const FROZEN_SECONDS: u64 = 3_600;
const ANIMATION_SECONDS: f32 = 0.5;

#[derive(Resource)]
pub(super) struct Still {
    out: PathBuf,
    frozen_at: Option<u32>,
    shot: bool,
}

pub(super) fn install(app: &mut App, out: PathBuf) {
    app.insert_resource(Still {
        out,
        frozen_at: None,
        shot: false,
    })
    .add_systems(Last, step.after(update_frame_count));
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
        Some(at) if !still.shot && frames.0 >= at + SETTLE_FRAMES => {
            still.shot = true;
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(still.out.clone()));
            info!("Still capture requested at frame {}", frames.0);
        }
        Some(_) => {}
    }
}
