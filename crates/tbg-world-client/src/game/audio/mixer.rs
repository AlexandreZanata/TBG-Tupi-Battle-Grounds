//! Real-time pure-Rust stereo 48 kHz mixer with spatial panning, region crossfading, and voice ducking.

use std::{
    f32::consts::FRAC_PI_4,
    sync::{Arc, Mutex},
};

use bevy::prelude::*;

use super::{
    decode::{AudioClip, TARGET_SAMPLE_RATE},
    profile::{self, MAX_ACTIVE_SFX, OPEN_CUTOFF_HZ, SfxShape},
};

pub const SAMPLE_RATE: u32 = TARGET_SAMPLE_RATE;

const AMBIENT_CROSSFADE_S: f32 = 2.0;
const DUCK_TARGET_GAIN: f32 = 0.55;
const DUCK_ATTACK_STEP: f32 = 1.0 / (0.12 * SAMPLE_RATE as f32);
const DUCK_RELEASE_STEP: f32 = 1.0 / (0.35 * SAMPLE_RATE as f32);

/// Effective normalized bus levels pushed from `SettingsState`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BusGains {
    pub master: f32,
    pub ambient: f32,
    pub sfx: f32,
    pub voice: f32,
    pub dialogue: f32,
    pub muted: bool,
}

impl Default for BusGains {
    fn default() -> Self {
        Self {
            master: 0.85,
            ambient: 0.65,
            sfx: 0.90,
            voice: 0.95,
            dialogue: 0.95,
            muted: false,
        }
    }
}

impl BusGains {
    pub fn sanitized(self) -> Self {
        let clamp = |v: f32, fb: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { fb };
        Self {
            master: clamp(self.master, 0.85),
            ambient: clamp(self.ambient, 0.65),
            sfx: clamp(self.sfx, 0.90),
            voice: clamp(self.voice, 0.95),
            dialogue: clamp(self.dialogue, 0.95),
            muted: self.muted,
        }
    }

    pub fn effective(self, bus_level: f32) -> f32 {
        if self.muted {
            0.0
        } else {
            self.master * bus_level
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    coefficients: [f32; 5],
    left: [f32; 2],
    right: [f32; 2],
}

impl Biquad {
    /// Transposed direct form II on one channel.
    fn step(coefficients: [f32; 5], memory: &mut [f32; 2], input: f32) -> f32 {
        let [b0, b1, b2, a1, a2] = coefficients;
        let output = b0 * input + memory[0];
        memory[0] = b1 * input - a1 * output + memory[1];
        memory[1] = b2 * input - a2 * output;
        output
    }

    fn process(&mut self, (left, right): (f32, f32)) -> (f32, f32) {
        (
            Self::step(self.coefficients, &mut self.left, left),
            Self::step(self.coefficients, &mut self.right, right),
        )
    }
}

#[derive(Clone)]
struct ActiveOneShot {
    clip: Arc<AudioClip>,
    /// Read position in source frames. A pitch-varied play advances by `rate` per output frame.
    position: f64,
    rate: f64,
    gain_l: f32,
    gain_r: f32,
    /// Level before panning, the loudness both backends compare when a voice is replaced.
    level: f32,
    priority: u8,
    distance_filter: Option<Biquad>,
}

impl ActiveOneShot {
    fn centered(clip: Arc<AudioClip>) -> Self {
        Self {
            clip,
            position: 0.0,
            rate: 1.0,
            gain_l: 1.0,
            gain_r: 1.0,
            level: 1.0,
            priority: u8::MAX,
            distance_filter: None,
        }
    }

    fn finished(&self) -> bool {
        self.position >= clip_frames(&self.clip) as f64
    }

    fn played_s(&self) -> f32 {
        (self.position / self.rate.max(0.01) / f64::from(SAMPLE_RATE)) as f32
    }

    /// The next output frame, or `None` once the clip has ended.
    fn next_frame(&mut self) -> Option<(f32, f32)> {
        let total = clip_frames(&self.clip);
        let index = self.position as usize;
        if index >= total {
            return None;
        }
        let frame = read_frame(&self.clip, index);
        let fraction = (self.position - index as f64) as f32;
        let frame = if fraction > 0.0 && index + 1 < total {
            let next = read_frame(&self.clip, index + 1);
            (
                frame.0 + (next.0 - frame.0) * fraction,
                frame.1 + (next.1 - frame.1) * fraction,
            )
        } else {
            frame
        };
        self.position += self.rate;
        Some(match self.distance_filter.as_mut() {
            Some(filter) => filter.process(frame),
            None => frame,
        })
    }
}

#[derive(Clone)]
struct AmbientTrack {
    clip_id: String,
    clip: Arc<AudioClip>,
    frame_pos: usize,
}

/// Thread-safe real-time audio mixer shared between Bevy update systems and native audio threads.
pub struct MixerEngine {
    buses: BusGains,
    ambient_primary: Option<AmbientTrack>,
    ambient_fading: Option<AmbientTrack>,
    crossfade_progress: f32,
    sfx_pool: Vec<ActiveOneShot>,
    voice_slot: Option<ActiveOneShot>,
    dialogue_slot: Option<ActiveOneShot>,
    #[cfg(not(target_arch = "wasm32"))]
    dialogue_epoch: u64,
    ambient_duck: f32,
}

impl Default for MixerEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MixerEngine {
    pub fn new() -> Self {
        Self {
            buses: BusGains::default(),
            ambient_primary: None,
            ambient_fading: None,
            crossfade_progress: 1.0,
            sfx_pool: Vec::with_capacity(MAX_ACTIVE_SFX),
            voice_slot: None,
            dialogue_slot: None,
            #[cfg(not(target_arch = "wasm32"))]
            dialogue_epoch: 0,
            ambient_duck: 1.0,
        }
    }

    pub fn set_gains(&mut self, gains: BusGains) {
        self.buses = gains.sanitized();
    }

    /// Switches the active looping ambient track, crossfading smoothly over 2 seconds.
    pub fn set_ambient(&mut self, clip_id: &str, clip: Arc<AudioClip>) {
        if self
            .ambient_primary
            .as_ref()
            .is_some_and(|current| current.clip_id == clip_id)
        {
            return;
        }
        self.ambient_fading = self.ambient_primary.take();
        self.ambient_primary = Some(AmbientTrack {
            clip_id: clip_id.to_owned(),
            clip,
            frame_pos: 0,
        });
        self.crossfade_progress = if self.ambient_fading.is_some() {
            0.0
        } else {
            1.0
        };
    }

    /// Triggers a positioned one-shot. When every voice is busy the newcomer replaces the
    /// least important one, or is dropped if all of them matter more.
    pub fn play_shaped(&mut self, clip: Arc<AudioClip>, shape: SfxShape) {
        if !shape.gain.is_finite() || shape.gain <= 0.002 {
            return;
        }
        let level = shape.gain.clamp(0.0, 1.5);
        let (gain_l, gain_r) = constant_power_pan(shape.pan, level);
        let rate = if shape.rate.is_finite() {
            f64::from(shape.rate.clamp(0.5, 2.0))
        } else {
            1.0
        };
        // The coefficients are computed here, on the caller's thread, never in the callback.
        let distance_filter = (shape.cutoff_hz < OPEN_CUTOFF_HZ).then(|| Biquad {
            coefficients: profile::lowpass(shape.cutoff_hz, SAMPLE_RATE as f32),
            ..Default::default()
        });
        let shot = ActiveOneShot {
            clip,
            position: 0.0,
            rate,
            gain_l,
            gain_r,
            level,
            priority: shape.priority,
            distance_filter,
        };
        if self.sfx_pool.len() < MAX_ACTIVE_SFX {
            self.sfx_pool.push(shot);
        } else if let Some(weakest) = profile::steal(
            self.sfx_pool
                .iter()
                .map(|s| (s.priority, s.level, s.played_s())),
            shape.priority,
        ) {
            self.sfx_pool[weakest] = shot;
        }
    }

    /// Plays a centered player voice bark, replacing any older line cleanly.
    pub fn play_voice(&mut self, clip: Arc<AudioClip>) {
        if self.dialogue_slot.is_none() {
            self.voice_slot = Some(ActiveOneShot::centered(clip));
        }
    }

    /// Invalidates pending dialogue decoding and immediately ends the previous line.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn next_dialogue(&mut self) -> u64 {
        self.dialogue_epoch = self.dialogue_epoch.wrapping_add(1);
        self.dialogue_slot = None;
        self.dialogue_epoch
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn play_dialogue(&mut self, epoch: u64, clip: Arc<AudioClip>, gain: f32, pan: f32) {
        if epoch == self.dialogue_epoch {
            let mut shot = ActiveOneShot::centered(clip);
            (shot.gain_l, shot.gain_r) = constant_power_pan(pan, gain);
            self.voice_slot = None;
            self.dialogue_slot = Some(shot);
        }
    }

    #[cfg(test)]
    pub fn current_duck_factor(&self) -> f32 {
        self.ambient_duck
    }

    #[cfg(test)]
    pub fn active_sfx_priorities(&self) -> Vec<u8> {
        self.sfx_pool.iter().map(|shot| shot.priority).collect()
    }

    #[cfg(test)]
    pub fn active_ambient_id(&self) -> Option<&str> {
        self.ambient_primary
            .as_ref()
            .map(|track| track.clip_id.as_str())
    }

    #[cfg(test)]
    pub fn is_crossfading(&self) -> bool {
        self.ambient_fading.is_some() && self.crossfade_progress < 1.0
    }

    /// Renders stereo interleaved `f32` samples into `out` (length must be even).
    pub fn render_interleaved(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        if frames == 0 {
            return;
        }
        if self.buses.muted || self.buses.master <= 0.0001 {
            out.fill(0.0);
            self.advance_silently(frames);
            return;
        }

        let ambient_base = self.buses.effective(self.buses.ambient);
        let sfx_base = self.buses.effective(self.buses.sfx);
        let voice_base = self.buses.effective(self.buses.voice);
        let dialogue_base = self.buses.effective(self.buses.dialogue);
        let fade_step = 1.0 / (AMBIENT_CROSSFADE_S * SAMPLE_RATE as f32);

        for stereo in out.chunks_exact_mut(2) {
            self.step_ducking();
            let (amb_l, amb_r) = self.mix_ambient_frame(fade_step);
            let ducked_amb = ambient_base * self.ambient_duck;

            let (sfx_l, sfx_r) = self.mix_sfx_frame();
            let (vox_l, vox_r) = self.mix_voice_frame();
            let (npc_l, npc_r) = self
                .dialogue_slot
                .as_mut()
                .and_then(|shot| {
                    shot.next_frame()
                        .map(|(left, right)| (left * shot.gain_l, right * shot.gain_r))
                })
                .unwrap_or((0., 0.));

            let raw_l =
                amb_l * ducked_amb + sfx_l * sfx_base + vox_l * voice_base + npc_l * dialogue_base;
            let raw_r =
                amb_r * ducked_amb + sfx_r * sfx_base + vox_r * voice_base + npc_r * dialogue_base;

            stereo[0] = soft_limit(raw_l);
            stereo[1] = soft_limit(raw_r);
        }

        self.sfx_pool.retain(|s| !s.finished());
        if self
            .dialogue_slot
            .as_ref()
            .is_some_and(ActiveOneShot::finished)
        {
            self.dialogue_slot = None;
        }
        if self
            .voice_slot
            .as_ref()
            .is_some_and(ActiveOneShot::finished)
        {
            self.voice_slot = None;
        }
    }

    fn advance_silently(&mut self, frames: usize) {
        if let Some(track) = self.ambient_primary.as_mut() {
            let total = clip_frames(&track.clip).max(1);
            track.frame_pos = (track.frame_pos + frames) % total;
        }
        self.ambient_fading = None;
        self.crossfade_progress = 1.0;
        for shot in &mut self.sfx_pool {
            shot.position += frames as f64 * shot.rate;
        }
        self.sfx_pool.retain(|s| !s.finished());
        for slot in [&mut self.voice_slot, &mut self.dialogue_slot] {
            if let Some(voice) = slot.as_mut() {
                voice.position += frames as f64;
                if voice.finished() {
                    *slot = None;
                }
            }
        }
    }

    fn step_ducking(&mut self) {
        if self.voice_slot.is_some()
            || (self.dialogue_slot.is_some() && self.buses.dialogue > 0.002)
        {
            self.ambient_duck = (self.ambient_duck - DUCK_ATTACK_STEP).max(DUCK_TARGET_GAIN);
        } else {
            self.ambient_duck = (self.ambient_duck + DUCK_RELEASE_STEP).min(1.0);
        }
    }

    fn mix_ambient_frame(&mut self, fade_step: f32) -> (f32, f32) {
        let mut out_l = 0.0;
        let mut out_r = 0.0;

        let primary_weight = if self.ambient_fading.is_some() {
            self.crossfade_progress.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if let Some(track) = self.ambient_primary.as_mut() {
            let (l, r) = sample_looping(&track.clip, &mut track.frame_pos);
            out_l += l * primary_weight;
            out_r += r * primary_weight;
        }
        if let Some(fading) = self.ambient_fading.as_mut() {
            let (l, r) = sample_looping(&fading.clip, &mut fading.frame_pos);
            let fade_out = 1.0 - primary_weight;
            out_l += l * fade_out;
            out_r += r * fade_out;
            self.crossfade_progress = (self.crossfade_progress + fade_step).min(1.0);
            if self.crossfade_progress >= 1.0 {
                self.ambient_fading = None;
            }
        }
        (out_l, out_r)
    }

    fn mix_sfx_frame(&mut self) -> (f32, f32) {
        let mut out_l = 0.0;
        let mut out_r = 0.0;
        for shot in &mut self.sfx_pool {
            if let Some((l, r)) = shot.next_frame() {
                out_l += l * shot.gain_l;
                out_r += r * shot.gain_r;
            }
        }
        (out_l, out_r)
    }

    fn mix_voice_frame(&mut self) -> (f32, f32) {
        let Some(voice) = self.voice_slot.as_mut() else {
            return (0.0, 0.0);
        };
        voice.next_frame().unwrap_or((0.0, 0.0))
    }
}

/// Bevy resource wrapping the real-time thread-safe mixer.
#[derive(Resource, Clone, Default)]
pub struct SharedMixer(pub Arc<Mutex<MixerEngine>>);

fn constant_power_pan(pan: f32, gain: f32) -> (f32, f32) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * FRAC_PI_4;
    let norm = std::f32::consts::SQRT_2;
    (angle.cos() * norm * gain, angle.sin() * norm * gain)
}

fn soft_limit(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    (sample * 0.95).tanh()
}

fn clip_frames(clip: &AudioClip) -> usize {
    let ch = usize::from(clip.channels.max(1));
    clip.samples.len() / ch
}

fn sample_looping(clip: &AudioClip, frame_pos: &mut usize) -> (f32, f32) {
    let total = clip_frames(clip);
    if total == 0 {
        return (0.0, 0.0);
    }
    let idx = *frame_pos % total;
    *frame_pos = (idx + 1) % total;
    read_frame(clip, idx)
}

fn read_frame(clip: &AudioClip, frame_idx: usize) -> (f32, f32) {
    if clip.channels >= 2 {
        let base = frame_idx * 2;
        (clip.samples[base], clip.samples[base + 1])
    } else {
        let mono = clip.samples[frame_idx];
        (mono, mono)
    }
}
