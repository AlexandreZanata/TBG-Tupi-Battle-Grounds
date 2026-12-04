//! Two cached interface cues use the native mixer without loading a world or ambient track.

use super::{
    decode::{AudioBank, AudioClip},
    mixer::{BusGains, SharedMixer},
    profile::{OPEN_CUTOFF_HZ, SfxShape},
};
use crate::game::settings::SettingsState;
use bevy::prelude::*;
use std::{path::PathBuf, sync::Arc};

#[derive(Message)]
pub(crate) struct Activate(pub bool);
#[derive(Resource)]
struct Clips {
    open: Option<Arc<AudioClip>>,
    close: Option<Arc<AudioClip>>,
}

pub(crate) struct Plugin(pub PathBuf);

impl bevy::app::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        let mut bank = AudioBank::default();
        bank.load_from_asset_root(&self.0.to_string_lossy());
        let clips = Clips {
            open: bank.load_clip("sfx_ui_bag_open_01"),
            close: bank.load_clip("sfx_ui_bag_close_01"),
        };
        let mixer = SharedMixer::default();
        #[cfg(target_os = "linux")]
        app.insert_resource(super::output_linux::LinuxAudioOutput::start(mixer.clone()));
        #[cfg(target_os = "windows")]
        app.insert_resource(super::output_windows::WindowsAudioOutput::start(
            mixer.clone(),
        ));
        app.insert_resource(clips)
            .insert_resource(mixer)
            .add_message::<Activate>()
            .add_systems(Last, play);
    }
}

fn play(
    mut actions: MessageReader<Activate>,
    settings: Res<SettingsState>,
    clips: Res<Clips>,
    mixer: Res<SharedMixer>,
) {
    for action in actions.read() {
        let cue = if action.0 { &clips.close } else { &clips.open };
        if let Some(clip) = cue
            && let Ok(mut engine) = mixer.0.lock()
        {
            engine.set_gains(BusGains {
                master: settings.master_volume,
                sfx: settings.sfx_volume,
                muted: settings.muted,
                ..default()
            });
            engine.play_shaped(
                clip.clone(),
                SfxShape {
                    gain: 0.32,
                    pan: 0.,
                    priority: 40,
                    rate: 1.,
                    cutoff_hz: OPEN_CUTOFF_HZ,
                },
            );
        }
    }
}
