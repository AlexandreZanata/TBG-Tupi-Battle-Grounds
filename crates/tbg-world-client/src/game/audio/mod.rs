//! Cross-platform zero-`-dev`-deps game audio engine (`lewton` + PulseAudio/WinMM/WebAudio).

pub mod decode;
pub mod mixer;
pub mod triggers;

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
        ));

        app.insert_resource(bank)
            .insert_resource(mixer.clone())
            .init_resource::<triggers::AudioTriggers>();

        #[cfg(target_os = "linux")]
        {
            let device = output_linux::LinuxAudioOutput::start(mixer);
            app.insert_resource(device);
            app.add_systems(Update, triggers::drive_native_audio);
        }

        #[cfg(target_os = "windows")]
        {
            let device = output_windows::WindowsAudioOutput::start(mixer);
            app.insert_resource(device);
            app.add_systems(Update, triggers::drive_native_audio);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let _ = mixer;
            app.init_asset::<decode::OggBlobAsset>()
                .init_asset_loader::<decode::OggBlobLoader>()
                .insert_non_send(output_web::WebAudioBackend::default())
                .add_systems(Update, triggers::drive_web_audio);
        }

        #[cfg(not(any(target_os = "linux", target_os = "windows", target_arch = "wasm32")))]
        {
            app.add_systems(Update, triggers::drive_native_audio);
        }
    }
}
