//! Real-time pure-Rust stereo 48 kHz mixer with spatial panning, region crossfading, and voice ducking.

use std::{
    f32::consts::FRAC_PI_4,
    sync::{Arc, Mutex},
};

use bevy::prelude::*;

use super::decode::{AudioClip, TARGET_SAMPLE_RATE};

pub const SAMPLE_RATE: u32 = TARGET_SAMPLE_RATE;
pub const MAX_HEARING_DISTANCE_M: f32 = 28.0;

const MAX_ACTIVE_SFX: usize = 24;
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
    pub muted: bool,
}

impl Default for BusGains {
    fn default() -> Self {
        Self {
            master: 0.85,
            ambient: 0.65,
            sfx: 0.90,
            voice: 0.95,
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

/// Computes `(distance_attenuation_gain, stereo_pan)` for a world delta `(dx_m, dz_m)`
/// relative to a listener facing `listener_yaw` radians (0 = +Z forward, right = -X/+Z basis).
pub fn spatial_gain_and_pan(dx_m: f32, dz_m: f32, listener_yaw: f32) -> (f32, f32) {
    let dist = dx_m.hypot(dz_m);
    if !dist.is_finite() || dist >= MAX_HEARING_DISTANCE_M {
        return (0.0, 0.0);
    }
    let ratio = (1.0 - dist / MAX_HEARING_DISTANCE_M).clamp(0.0, 1.0);
    let gain = ratio * ratio;
    if dist < 0.05 {
        return (gain, 0.0);
    }
    // World forward is +Z rotated around Y by `yaw`: forward = (sin(yaw), cos(yaw)),
    // right = (-cos(yaw), sin(yaw)) in +X right-handed coordinates seen from behind player.
    let right_x = -listener_yaw.cos();
    let right_z = listener_yaw.sin();
    let pan = ((dx_m * right_x + dz_m * right_z) / dist).clamp(-0.85, 0.85);
    (gain, pan)
}

#[derive(Clone)]
struct ActiveOneShot {
    clip: Arc<AudioClip>,
    frame_pos: usize,
    gain_l: f32,
    gain_r: f32,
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

    /// Triggers a spatialized one-shot sound effect (`gain` in `[0, 1.5]`, `pan` in `[-1, 1]`).
    pub fn play_sfx(&mut self, clip: Arc<AudioClip>, gain: f32, pan: f32) {
        if !gain.is_finite() || gain <= 0.002 {
            return;
        }
        let clamped_gain = gain.clamp(0.0, 1.5);
        let (gain_l, gain_r) = constant_power_pan(pan, clamped_gain);
        let shot = ActiveOneShot {
            clip,
            frame_pos: 0,
            gain_l,
            gain_r,
        };
        if self.sfx_pool.len() < MAX_ACTIVE_SFX {
            self.sfx_pool.push(shot);
        } else if let Some((lowest_idx, _)) = self
            .sfx_pool
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.gain_l + a.gain_r).total_cmp(&(b.gain_l + b.gain_r)))
        {
            self.sfx_pool[lowest_idx] = shot;
        }
    }

    /// Plays a centered player voice bark, replacing any older line cleanly.
    pub fn play_voice(&mut self, clip: Arc<AudioClip>) {
        self.voice_slot = Some(ActiveOneShot {
            clip,
            frame_pos: 0,
            gain_l: 1.0,
            gain_r: 1.0,
        });
    }

    #[cfg(test)]
    pub fn current_duck_factor(&self) -> f32 {
        self.ambient_duck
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
        let fade_step = 1.0 / (AMBIENT_CROSSFADE_S * SAMPLE_RATE as f32);

        for stereo in out.chunks_exact_mut(2) {
            self.step_ducking();
            let (amb_l, amb_r) = self.mix_ambient_frame(fade_step);
            let ducked_amb = ambient_base * self.ambient_duck;

            let (sfx_l, sfx_r) = self.mix_sfx_frame();
            let (vox_l, vox_r) = self.mix_voice_frame();

            let raw_l = amb_l * ducked_amb + sfx_l * sfx_base + vox_l * voice_base;
            let raw_r = amb_r * ducked_amb + sfx_r * sfx_base + vox_r * voice_base;

            stereo[0] = soft_limit(raw_l);
            stereo[1] = soft_limit(raw_r);
        }

        self.sfx_pool.retain(|s| s.frame_pos < clip_frames(&s.clip));
        if self
            .voice_slot
            .as_ref()
            .is_some_and(|v| v.frame_pos >= clip_frames(&v.clip))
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
            shot.frame_pos += frames;
        }
        self.sfx_pool.retain(|s| s.frame_pos < clip_frames(&s.clip));
        if let Some(voice) = self.voice_slot.as_mut() {
            voice.frame_pos += frames;
            if voice.frame_pos >= clip_frames(&voice.clip) {
                self.voice_slot = None;
            }
        }
    }

    fn step_ducking(&mut self) {
        if self.voice_slot.is_some() {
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
            if let Some((l, r)) = sample_oneshot(&shot.clip, &mut shot.frame_pos) {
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
        sample_oneshot(&voice.clip, &mut voice.frame_pos).unwrap_or((0.0, 0.0))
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

fn sample_oneshot(clip: &AudioClip, frame_pos: &mut usize) -> Option<(f32, f32)> {
    let total = clip_frames(clip);
    if *frame_pos >= total {
        return None;
    }
    let idx = *frame_pos;
    *frame_pos += 1;
    Some(read_frame(clip, idx))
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
