//! Desktop browser Web Audio API playback backend (`AudioContext` + per-bus `GainNode`s).

use std::{collections::HashMap, sync::Arc};

use bevy::prelude::*;
use web_sys::{AudioBuffer, AudioBufferSourceNode, AudioContext, GainNode};

use super::{
    decode::{AudioBank, AudioClip, OggBlobAsset},
    mixer::BusGains,
};

#[derive(Clone)]
pub struct WebPlayRequest {
    pub id: String,
    pub path: String,
    pub kind: WebPlayKind,
    pub gain: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebPlayKind {
    Ambient,
    Sfx,
    Voice,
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
    queued: Vec<WebPlayRequest>,
}

impl WebAudioBackend {
    pub fn queue(&mut self, request: WebPlayRequest) {
        self.queued.push(request);
    }

    pub fn update(
        &mut self,
        gains: BusGains,
        user_gesture: bool,
        asset_server: &AssetServer,
        blobs: &Assets<OggBlobAsset>,
        bank: &mut AudioBank,
    ) {
        if user_gesture {
            self.ensure_context();
            if let Some(ctx) = self.ctx.as_ref() {
                let _ = ctx.resume();
            }
        }
        self.apply_gains(gains);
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
            if !self.decoded_buffers.contains_key(&item.id) {
                if let Some(clip) = bank.cached_clip(&item.id) {
                    if let Some(buf) = clip_to_audio_buffer(&ctx, &clip) {
                        self.decoded_buffers.insert(item.id.clone(), buf);
                    }
                } else {
                    let handle = self
                        .pending_assets
                        .entry(item.id.clone())
                        .or_insert_with(|| asset_server.load(format!("audio/{}", item.path)));
                    if let Some(blob) = blobs.get(&*handle) {
                        if let Some(clip) = super::decode::decode_ogg_bytes(&blob.0).map(Arc::new) {
                            bank.insert_cached_clip(&item.id, Some(clip.clone()));
                            if let Some(buf) = clip_to_audio_buffer(&ctx, &clip) {
                                self.decoded_buffers.insert(item.id.clone(), buf);
                            }
                        }
                    } else {
                        retry.push(item);
                        continue;
                    }
                }
            }
            if let Some(buf) = self.decoded_buffers.get(&item.id).cloned() {
                self.start_buffer(&ctx, &item, buf);
            }
        }
        self.queued = retry;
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
            WebPlayKind::Sfx => {
                if let Ok(local_gain) = ctx.create_gain() {
                    local_gain.gain().set_value(item.gain.clamp(0.0, 1.5));
                    let _ = src.connect_with_audio_node(&local_gain);
                    if let Some(bus) = self.sfx_gain.as_ref() {
                        let _ = local_gain.connect_with_audio_node(bus);
                    }
                    let _ = src.start();
                }
            }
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
