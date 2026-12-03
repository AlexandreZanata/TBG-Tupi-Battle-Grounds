//! Resolves native cues off the frame thread, preserving event order and the shared mixer.

use std::{
    sync::mpsc::{Sender, channel},
    time::{Duration, Instant},
};

use bevy::prelude::*;

use super::{decode::AudioBank, mixer::SharedMixer, profile::SfxShape};

/// An effect still undecoded after this long would be heard detached from its moment.
const LATE_SFX: Duration = Duration::from_millis(400);

pub(super) enum Play {
    Ambient,
    Sfx(SfxShape),
    Voice,
    /// Decode ahead so the first audible use starts on its frame.
    Warm,
}

pub(super) struct Request {
    id: String,
    play: Play,
    asked: Instant,
}

impl Request {
    fn run(self, bank: &mut AudioBank, mixer: &SharedMixer) {
        let Some(clip) = bank.load_clip(&self.id) else {
            return;
        };
        let late = self.asked.elapsed() > LATE_SFX;
        let Ok(mut engine) = mixer.0.lock() else {
            return;
        };
        match self.play {
            Play::Ambient => engine.set_ambient(&self.id, clip),
            Play::Sfx(shape) if !late => engine.play_shaped(clip, shape),
            Play::Voice => engine.play_voice(clip),
            Play::Sfx(_) | Play::Warm => {}
        }
    }
}

#[cfg(test)]
impl Request {
    /// The requested clip and, for an effect, how it was shaped.
    pub(super) fn heard(self) -> (String, Option<SfxShape>) {
        let shape = match self.play {
            Play::Sfx(shape) => Some(shape),
            _ => None,
        };
        (self.id, shape)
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
                    request.run(&mut bank, &mixer);
                }
            })
        {
            warn!("Could not start audio decoder thread ({error}); using inline playback");
        }
        Self(sender)
    }

    /// A playback whose requests are captured instead of decoded, for trigger tests.
    #[cfg(test)]
    pub(super) fn probe() -> (Self, std::sync::mpsc::Receiver<Request>) {
        let (sender, requests) = channel::<Request>();
        (Self(sender), requests)
    }

    pub(super) fn play(&self, id: &str, play: Play, bank: &mut AudioBank, mixer: &SharedMixer) {
        let request = Request {
            id: id.into(),
            play,
            asked: Instant::now(),
        };
        // If the host cannot provide a worker, preserve audible feedback.
        if let Err(request) = self.0.send(request) {
            request.0.run(bank, mixer);
        }
    }
}
