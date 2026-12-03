//! One playback interface over the native mixer worker and the browser Web Audio graph.

use super::{decode::AudioBank, profile::SfxShape};

#[cfg(target_arch = "wasm32")]
use super::output_web::{WebAudioBackend, WebPlayKind, WebPlayRequest};
#[cfg(not(target_arch = "wasm32"))]
use super::{
    mixer::SharedMixer,
    native_playback::{NativePlayback, Play},
};

pub(super) enum PlaySink<'a> {
    #[cfg(not(target_arch = "wasm32"))]
    Native {
        mixer: &'a SharedMixer,
        playback: &'a NativePlayback,
    },
    #[cfg(target_arch = "wasm32")]
    Web { backend: &'a mut WebAudioBackend },
}

impl PlaySink<'_> {
    pub(super) fn play_ambient(&mut self, bank: &mut AudioBank, region_key: &str) {
        let Some(entry) = bank.ambient_for_region(region_key).cloned() else {
            return;
        };
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer, playback } => {
                playback.play(&entry.id, Play::Ambient, bank, mixer)
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => backend.queue(WebPlayRequest::new(
                entry.id,
                entry.path,
                WebPlayKind::Ambient,
            )),
        }
    }

    pub(super) fn play_sfx(&mut self, bank: &mut AudioBank, id: &str, path: &str, shape: SfxShape) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer, playback } => playback.play(id, Play::Sfx(shape), bank, mixer),
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => {
                let _ = bank;
                backend.queue(WebPlayRequest::new(
                    id.to_owned(),
                    path.to_owned(),
                    WebPlayKind::Sfx(shape),
                ));
            }
        }
        let _ = path;
    }

    pub(super) fn play_voice(&mut self, bank: &mut AudioBank, id: &str, path: &str) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer, playback } => playback.play(id, Play::Voice, bank, mixer),
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => {
                let _ = bank;
                backend.queue(WebPlayRequest::new(
                    id.to_owned(),
                    path.to_owned(),
                    WebPlayKind::Voice,
                ));
            }
        }
        let _ = path;
    }

    /// Decode or fetch a clip before its first audible use.
    pub(super) fn warm(&mut self, bank: &mut AudioBank, id: &str, path: &str) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer, playback } => playback.play(id, Play::Warm, bank, mixer),
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => {
                let _ = bank;
                backend.warm(id, path);
            }
        }
        let _ = path;
    }
}
