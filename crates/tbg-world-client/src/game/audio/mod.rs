//! Cross-platform zero-`-dev`-deps game audio engine (`lewton` + PulseAudio/WinMM/WebAudio).

mod barks;
pub mod decode;
#[cfg(not(target_arch = "wasm32"))]
mod dialogue;
#[cfg(not(target_arch = "wasm32"))]
mod dialogue_assets;
mod emit;
mod entity_events;
mod hearth;
mod interface_events;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod launcher_audio;
pub mod mixer;
mod moment_events;
mod portal;
pub mod profile;
mod sink;
pub mod triggers;
mod variation;
mod wildlife;

#[cfg(not(target_arch = "wasm32"))]
mod native_playback;
#[cfg(target_os = "linux")]
mod output_linux;
#[cfg(target_arch = "wasm32")]
mod output_web;
#[cfg(target_os = "windows")]
mod output_windows;
#[cfg(test)]
mod tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod trigger_tests;

use bevy::prelude::*;

/// Asset directory path supplied by CLI/platform bootstrap so native decoders locate `audio/manifest.json`.
#[derive(Clone, Resource)]
pub(crate) struct AudioAssetRoot(pub String);

/// Initializes the shared mixer, loads `assets/audio/manifest.json`, and binds platform playback.
pub(crate) struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        let asset_root = app
            .world()
            .get_resource::<AudioAssetRoot>()
            .map_or_else(|| "assets".to_owned(), |root| root.0.clone());

        let mut bank = decode::AudioBank::default();
        bank.load_from_asset_root(&asset_root);
        let mixer = mixer::SharedMixer::default();

        #[cfg(not(target_arch = "wasm32"))]
        app.insert_resource(native_playback::NativePlayback::start(
            bank.clone(),
            mixer.clone(),
        ))
        .add_systems(Startup, dialogue::setup)
        .add_systems(Last, dialogue::update);

        // The drivers run in `Last`: every presentation cue pushed during `Update` and
        // `PostUpdate` (muzzle release after transform propagation included) sounds this frame.
        app.insert_resource(bank)
            .insert_resource(mixer.clone())
            .init_resource::<crate::game::cues::PresentationCues>()
            .init_resource::<triggers::AudioTriggers>();

        #[cfg(target_os = "linux")]
        {
            let device = output_linux::LinuxAudioOutput::start(mixer);
            app.insert_resource(device);
            app.add_systems(Last, triggers::drive_native_audio);
        }

        #[cfg(target_os = "windows")]
        {
            let device = output_windows::WindowsAudioOutput::start(mixer);
            app.insert_resource(device);
            app.add_systems(Last, triggers::drive_native_audio);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let _ = mixer;
            app.init_asset::<decode::OggBlobAsset>()
                .init_asset_loader::<decode::OggBlobLoader>()
                .insert_non_send(output_web::WebAudioBackend::default())
                .add_systems(Last, triggers::drive_web_audio);
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows", target_arch = "wasm32")))]
        {
            app.add_systems(Last, triggers::drive_native_audio);
        }
    }
}
