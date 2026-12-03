//! Desktop browser Web Audio API playback backend (`AudioContext`, per-bus `GainNode`s, panned effects).

use std::{collections::HashMap, sync::Arc};

use bevy::prelude::*;
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioNode, BiquadFilterType, GainNode,
};

use super::{
    decode::{AudioBank, AudioClip, OggBlobAsset},
    mixer::BusGains,
    profile::{self, LOWPASS_Q, MAX_ACTIVE_SFX, OPEN_CUTOFF_HZ, SfxShape},
};

/// An effect whose bytes arrive this late would be heard detached from its moment.
const LATE_SFX_S: f32 = 0.4;

#[derive(Clone)]
pub struct WebPlayRequest {
    pub id: String,
    pub path: String,
    pub kind: WebPlayKind,
    asked: f32,
}

impl WebPlayRequest {
    pub fn new(id: String, path: String, kind: WebPlayKind) -> Self {
        Self {
            id,
            path,
            kind,
            asked: 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum WebPlayKind {
    Ambient,
    Sfx(SfxShape),
    Voice,
}

/// Where a clip's bytes are on their way from the asset server.
enum Fetch {
    Ready(Arc<AudioClip>),
    Pending,
    /// The file arrived and is not decodable Vorbis.
    Failed,
}

/// One sounding effect, kept so a full pool can give up its least important voice.
struct WebVoice {
    node: AudioBufferSourceNode,
    priority: u8,
    level: f32,
    started_at: f64,
    ends_at: f64,
}

/// `!Send` browser Web Audio API state kept in a Bevy `NonSendMut` resource on `wasm32`.
#[derive(Default)]
pub struct WebAudioBackend {
    ctx: Option<AudioContext>,
    master_gain: Option<GainNode>,
    ambient_gain: Option<GainNode>,
    sfx_gain: Option<GainNode>,
    voice_gain: Option<GainNode>,
    pending_assets: HashMap<String, Handle<OggBlobAsset>>,
    decoded_buffers: HashMap<String, AudioBuffer>,
    current_ambient_id: Option<String>,
    active_ambient_node: Option<AudioBufferSourceNode>,
    active_voice_node: Option<AudioBufferSourceNode>,
    active_sfx: Vec<WebVoice>,
    queued: Vec<WebPlayRequest>,
    warming: Vec<(String, String)>,
    now: f32,
}

impl WebAudioBackend {
    pub fn queue(&mut self, mut request: WebPlayRequest) {
        request.asked = self.now;
        self.queued.push(request);
    }

    /// Fetch and decode a clip before its first audible use.
    pub fn warm(&mut self, id: &str, path: &str) {
        if !self.decoded_buffers.contains_key(id) && !self.warming.iter().any(|(w, _)| w == id) {
            self.warming.push((id.to_owned(), path.to_owned()));
        }
    }

    pub fn update(
        &mut self,
        now: f32,
        gains: BusGains,
        user_gesture: bool,
        asset_server: &AssetServer,
        blobs: &Assets<OggBlobAsset>,
        bank: &mut AudioBank,
    ) {
        self.now = now;
        if user_gesture {
            self.ensure_context();
            if let Some(ctx) = self.ctx.as_ref() {
                let _ = ctx.resume();
            }
        }
        self.apply_gains(gains);
        self.warm_one(asset_server, blobs, bank);
        let Some(ctx) = self.ctx.clone() else {
            // Keep at most the most recent ambient request until the browser grants audio playback.
            if let Some(last_amb) = self
                .queued
                .iter()
                .rev()
                .find(|q| q.kind == WebPlayKind::Ambient)
                .cloned()
            {
                self.queued = vec![last_amb];
            } else {
                self.queued.clear();
            }
            return;
        };

        let items = std::mem::take(&mut self.queued);
        let mut retry = Vec::new();
        for item in items {
            if matches!(item.kind, WebPlayKind::Sfx(_)) && now - item.asked > LATE_SFX_S {
                continue;
            }
            if !self.decoded_buffers.contains_key(&item.id) {
                match self.clip(&item.id, &item.path, asset_server, blobs, bank) {
                    Fetch::Ready(clip) => {
                        if let Some(buf) = clip_to_audio_buffer(&ctx, &clip) {
                            self.decoded_buffers.insert(item.id.clone(), buf);
                        }
                    }
                    Fetch::Pending => {
                        retry.push(item);
                        continue;
                    }
                    Fetch::Failed => continue,
                }
            }
            if let Some(buf) = self.decoded_buffers.get(&item.id).cloned() {
                self.start_buffer(&ctx, &item, buf);
            }
        }
        self.queued = retry;
    }

    /// The decoded clip once its bytes have arrived. Starts the fetch on first request.
    fn clip(
        &mut self,
        id: &str,
        path: &str,
        asset_server: &AssetServer,
        blobs: &Assets<OggBlobAsset>,
        bank: &mut AudioBank,
    ) -> Fetch {
        if bank.is_cached(id) {
            // A corrupt file is remembered as silent instead of being decoded every frame.
            return bank.cached_clip(id).map_or(Fetch::Failed, Fetch::Ready);
        }
        let handle = self
            .pending_assets
            .entry(id.to_owned())
            .or_insert_with(|| asset_server.load(format!("audio/{path}")));
        let Some(blob) = blobs.get(&*handle) else {
            return Fetch::Pending;
        };
        let clip = super::decode::decode_ogg_bytes(&blob.0).map(Arc::new);
        bank.insert_cached_clip(id, clip.clone());
        clip.map_or(Fetch::Failed, Fetch::Ready)
    }

    /// Decode at most one warmed clip per frame so a new loadout never stalls rendering.
    fn warm_one(
        &mut self,
        asset_server: &AssetServer,
        blobs: &Assets<OggBlobAsset>,
        bank: &mut AudioBank,
    ) {
        let mut budget = 1;
        for (id, path) in std::mem::take(&mut self.warming) {
            if bank.is_cached(&id) {
                continue;
            }
            if budget == 0 {
                self.warming.push((id, path));
                continue;
            }
            match self.clip(&id, &path, asset_server, blobs, bank) {
                Fetch::Pending => self.warming.push((id, path)),
                Fetch::Ready(_) | Fetch::Failed => budget -= 1,
            }
        }
    }

    fn ensure_context(&mut self) {
        if self.ctx.is_some() {
            return;
        }
        let Ok(ctx) = AudioContext::new() else {
            return;
        };
        let Ok(master) = ctx.create_gain() else {
            return;
        };
        let Ok(ambient) = ctx.create_gain() else {
            return;
        };
        let Ok(sfx) = ctx.create_gain() else {
            return;
        };
        let Ok(voice) = ctx.create_gain() else {
            return;
        };
        let dest = ctx.destination();
        let _ = master.connect_with_audio_node(&dest);
        let _ = ambient.connect_with_audio_node(&master);
        let _ = sfx.connect_with_audio_node(&master);
        let _ = voice.connect_with_audio_node(&master);
        self.ctx = Some(ctx);
        self.master_gain = Some(master);
        self.ambient_gain = Some(ambient);
        self.sfx_gain = Some(sfx);
        self.voice_gain = Some(voice);
    }

    fn apply_gains(&self, gains: BusGains) {
        let g = gains.sanitized();
        let master = if g.muted { 0.0 } else { g.master };
        if let Some(node) = self.master_gain.as_ref() {
            node.gain().set_value(master);
        }
        if let Some(node) = self.ambient_gain.as_ref() {
            node.gain().set_value(g.ambient);
        }
        if let Some(node) = self.sfx_gain.as_ref() {
            node.gain().set_value(g.sfx);
        }
        if let Some(node) = self.voice_gain.as_ref() {
            node.gain().set_value(g.voice);
        }
    }

    fn start_buffer(&mut self, ctx: &AudioContext, item: &WebPlayRequest, buf: AudioBuffer) {
        let Ok(src) = ctx.create_buffer_source() else {
            return;
        };
        src.set_buffer(Some(&buf));
        match item.kind {
            WebPlayKind::Ambient => {
                if self.current_ambient_id.as_deref() == Some(&item.id) {
                    return;
                }
                if let Some(old) = self.active_ambient_node.take() {
                    let _ = old.stop();
                }
                src.set_loop(true);
                if let Some(bus) = self.ambient_gain.as_ref() {
                    let _ = src.connect_with_audio_node(bus);
                }
                let _ = src.start();
                self.current_ambient_id = Some(item.id.clone());
                self.active_ambient_node = Some(src);
            }
            WebPlayKind::Sfx(shape) => self.start_sfx(ctx, src, &buf, shape),
            WebPlayKind::Voice => {
                if let Some(old) = self.active_voice_node.take() {
                    let _ = old.stop();
                }
                if let Some(bus) = self.voice_gain.as_ref() {
                    let _ = src.connect_with_audio_node(bus);
                }
                let _ = src.start();
                self.active_voice_node = Some(src);
            }
        }
    }

    /// Source -> distance filter -> level -> stereo panner -> effects bus, under the same
    /// voice limit and replacement rule as the native mixer.
    fn start_sfx(
        &mut self,
        ctx: &AudioContext,
        src: AudioBufferSourceNode,
        buf: &AudioBuffer,
        shape: SfxShape,
    ) {
        if !shape.gain.is_finite() || shape.gain <= 0.002 {
            return;
        }
        let now = ctx.current_time();
        self.active_sfx.retain(|voice| voice.ends_at > now);
        if self.active_sfx.len() >= MAX_ACTIVE_SFX {
            let Some(weakest) = profile::steal(
                self.active_sfx
                    .iter()
                    .map(|v| (v.priority, v.level, (now - v.started_at) as f32)),
                shape.priority,
            ) else {
                return;
            };
            let _ = self.active_sfx.swap_remove(weakest).node.stop();
        }
        let (Ok(level), Ok(panner), Some(bus)) = (
            ctx.create_gain(),
            ctx.create_stereo_panner(),
            self.sfx_gain.as_ref(),
        ) else {
            return;
        };
        let rate = if shape.rate.is_finite() {
            shape.rate.clamp(0.5, 2.0)
        } else {
            1.0
        };
        src.playback_rate().set_value(rate);
        // The panner halves the power of a centered mono source. The native mixer keeps
        // it at unity, so restore that level here.
        let mono_makeup = if buf.number_of_channels() == 1 {
            std::f32::consts::SQRT_2
        } else {
            1.0
        };
        let gain = shape.gain.clamp(0.0, 1.5);
        level.gain().set_value(gain * mono_makeup);
        panner.pan().set_value(shape.pan.clamp(-1.0, 1.0));
        let filter = (shape.cutoff_hz < OPEN_CUTOFF_HZ)
            .then(|| ctx.create_biquad_filter().ok())
            .flatten();
        let head: &AudioNode = match filter.as_ref() {
            Some(filter) => {
                filter.set_type(BiquadFilterType::Lowpass);
                filter.frequency().set_value(shape.cutoff_hz);
                // Web Audio takes the low-pass Q in decibels.
                filter.q().set_value(20.0 * LOWPASS_Q.log10());
                let _ = filter.connect_with_audio_node(&level);
                let node: &AudioNode = filter;
                node
            }
            None => {
                let node: &AudioNode = &level;
                node
            }
        };
        let _ = src.connect_with_audio_node(head);
        let _ = level.connect_with_audio_node(&panner);
        let _ = panner.connect_with_audio_node(bus);
        let _ = src.start();
        self.active_sfx.push(WebVoice {
            node: src,
            priority: shape.priority,
            level: gain,
            started_at: now,
            ends_at: now + buf.duration() / f64::from(rate),
        });
    }
}

fn clip_to_audio_buffer(ctx: &AudioContext, clip: &AudioClip) -> Option<AudioBuffer> {
    let ch = u32::from(clip.channels.max(1));
    let frames = (clip.samples.len() / ch as usize) as u32;
    let buf = ctx
        .create_buffer(ch, frames, clip.sample_rate as f32)
        .ok()?;
    if ch == 1 {
        let _ = buf.copy_to_channel(&clip.samples, 0);
    } else {
        let mut left = Vec::with_capacity(frames as usize);
        let mut right = Vec::with_capacity(frames as usize);
        for pair in clip.samples.chunks_exact(2) {
            left.push(pair[0]);
            right.push(pair[1]);
        }
        let _ = buf.copy_to_channel(&left, 0);
        let _ = buf.copy_to_channel(&right, 1);
    }
    Some(buf)
}
