//! Resolves native cues off the frame thread, preserving event order and the shared mixer.

use std::sync::mpsc::{Sender, channel};

use bevy::prelude::*;

use super::{decode::AudioBank, mixer::SharedMixer};

pub(super) enum Cue {
    Ambient,
    Sfx { gain: f32, pan: f32 },
    Voice,
}

struct Request {
    id: String,
    cue: Cue,
}

impl Request {
    fn play(self, bank: &mut AudioBank, mixer: &SharedMixer) {
        let Some(clip) = bank.load_clip(&self.id) else {
            return;
        };
        if let Ok(mut engine) = mixer.0.lock() {
            match self.cue {
                Cue::Ambient => engine.set_ambient(&self.id, clip),
                Cue::Sfx { gain, pan } => engine.play_sfx(clip, gain, pan),
                Cue::Voice => engine.play_voice(clip),
            }
        }
    }
}

#[derive(Resource)]
pub(in crate::game) struct NativePlayback(Sender<Request>);

impl NativePlayback {
    pub(super) fn start(mut bank: AudioBank, mixer: SharedMixer) -> Self {
        let (sender, requests) = channel::<Request>();
        if let Err(error) = std::thread::Builder::new()
            .name("origins-audio-decode".into())
            .spawn(move || {
                for request in requests {
                    request.play(&mut bank, &mixer);
                }
            })
        {
            warn!("Could not start audio decoder thread ({error}); using inline playback");
        }
        Self(sender)
    }

    pub(super) fn play(&self, id: &str, cue: Cue, bank: &mut AudioBank, mixer: &SharedMixer) {
        // If the host cannot provide a worker, preserve audible feedback.
        if let Err(request) = self.0.send(Request { id: id.into(), cue }) {
            request.0.play(bank, mixer);
        }
    }
}
