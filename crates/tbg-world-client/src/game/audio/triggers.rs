//! Gameplay audio event triggers: region ambient crossfade, combat/death SFX, and localized barks.

use std::collections::HashMap;

use bevy::prelude::*;
use tbg_world_core::{content::DefinitionKind, preview_region_key};
use tbg_world_protocol::EntityLife;

use crate::game::{
    ClientStatus, GameCatalog, GameFrame, RenderEntity,
    mount_profile::weapon_profile,
    settings::SettingsState,
    sync::{ACTION_DUAL_ATTACK, ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT},
};

use super::{
    decode::AudioBank,
    mixer::{BusGains, spatial_gain_and_pan},
};

#[cfg(not(target_arch = "wasm32"))]
use super::mixer::SharedMixer;
#[cfg(target_arch = "wasm32")]
use super::output_web::{WebAudioBackend, WebPlayKind, WebPlayRequest};

const ACTION_STRIKE: u8 = 1;
const WILDLIFE_CALL_MAX_M: f32 = 24.0;
const WILDLIFE_CALL_GAIN: f32 = 0.55;
const WILDLIFE_CALL_MIN_S: f32 = 10.0;
const WILDLIFE_CALL_SPAN_S: f32 = 12.0;
const IDLE_BARK_MIN_S: f32 = 35.0;
const IDLE_BARK_SPAN_S: f32 = 30.0;

#[derive(Clone, Copy)]
struct SeenEntity {
    action_seq: u16,
    action: u8,
    life: EntityLife,
    hp: u16,
}

/// Tracks rising edges, cooldowns, and round-robin bark cursors without audio overlap spam.
#[derive(Resource)]
pub struct AudioTriggers {
    current_region: Option<String>,
    voice_profile: &'static str,
    seen: HashMap<(u64, u64), SeenEntity>,
    last_locale_seq: u32,
    next_idle_bark_at: f32,
    next_wildlife_call_at: f32,
    last_bark_at: HashMap<&'static str, f32>,
    last_any_bark_at: f32,
    bark_cursors: HashMap<&'static str, usize>,
    last_experience: u32,
    rng_state: u32,
}

impl Default for AudioTriggers {
    fn default() -> Self {
        Self {
            current_region: None,
            voice_profile: "explorer_default",
            seen: HashMap::new(),
            last_locale_seq: 0,
            next_idle_bark_at: 42.0,
            next_wildlife_call_at: 11.0,
            last_bark_at: HashMap::new(),
            last_any_bark_at: -30.0,
            bark_cursors: HashMap::new(),
            last_experience: 0,
            rng_state: 0x5A17_C0DE,
        }
    }
}

impl AudioTriggers {
    fn next_unit_f32(&mut self) -> f32 {
        // 32-bit xorshift keeps wildlife call and bark cadence lively without non-deterministic RNG crates.
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x.max(1);
        (self.rng_state & 0xFFFF) as f32 / 65535.0
    }

    fn can_bark(&self, event: &'static str, now: f32) -> bool {
        let min_gap = match event {
            "combat" => 14.0,
            "victory" => 10.0,
            "mount" => 8.0,
            "hurt" => 10.0,
            "idle" => 24.0,
            _ => 0.0,
        };
        if event != "greeting" && now - self.last_any_bark_at < 4.5 {
            return false;
        }
        self.last_bark_at
            .get(event)
            .is_none_or(|&prev| now - prev >= min_gap)
    }

    fn next_bark_index(&mut self, event: &'static str, count: usize) -> usize {
        let entry = self.bark_cursors.entry(event).or_insert(0);
        let idx = *entry % count.max(1);
        *entry = entry.wrapping_add(1);
        idx
    }

    fn mark_barked(&mut self, event: &'static str, now: f32) {
        self.last_bark_at.insert(event, now);
        self.last_any_bark_at = now;
    }
}

enum PlaySink<'a> {
    #[cfg(not(target_arch = "wasm32"))]
    Native { mixer: &'a SharedMixer },
    #[cfg(target_arch = "wasm32")]
    Web { backend: &'a mut WebAudioBackend },
}

impl PlaySink<'_> {
    fn sync_gains(&self, gains: BusGains) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer } => {
                if let Ok(mut guard) = mixer.0.lock() {
                    guard.set_gains(gains);
                }
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web { .. } => {
                let _ = gains;
            }
        }
    }

    fn play_ambient(&mut self, bank: &mut AudioBank, region_key: &str) {
        let Some(entry) = bank.ambient_for_region(region_key).cloned() else {
            return;
        };
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer } => {
                if let Some(clip) = bank.load_clip(&entry.id)
                    && let Ok(mut guard) = mixer.0.lock()
                {
                    guard.set_ambient(&entry.id, clip);
                }
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => backend.queue(WebPlayRequest {
                id: entry.id,
                path: entry.path,
                kind: WebPlayKind::Ambient,
                gain: 1.0,
            }),
        }
    }

    fn play_sfx(&mut self, bank: &mut AudioBank, id: &str, path: &str, gain: f32, pan: f32) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer } => {
                if let Some(clip) = bank.load_clip(id)
                    && let Ok(mut guard) = mixer.0.lock()
                {
                    guard.play_sfx(clip, gain, pan);
                }
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => {
                let _ = pan;
                backend.queue(WebPlayRequest {
                    id: id.to_owned(),
                    path: path.to_owned(),
                    kind: WebPlayKind::Sfx,
                    gain,
                });
            }
        }
        let _ = path;
    }

    fn play_voice(&mut self, bank: &mut AudioBank, id: &str, path: &str) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native { mixer } => {
                if let Some(clip) = bank.load_clip(id)
                    && let Ok(mut guard) = mixer.0.lock()
                {
                    guard.play_voice(clip);
                }
            }
            #[cfg(target_arch = "wasm32")]
            Self::Web { backend } => backend.queue(WebPlayRequest {
                id: id.to_owned(),
                path: path.to_owned(),
                kind: WebPlayKind::Voice,
                gain: 1.0,
            }),
        }
        let _ = path;
    }
}

/// Native Update system synchronizing Settings gains and dispatching combat/ambient/voice audio.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn drive_native_audio(
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mixer: Res<SharedMixer>,
    mut bank: ResMut<AudioBank>,
    mut triggers: ResMut<AudioTriggers>,
) {
    let mut sink = PlaySink::Native { mixer: &mixer };
    drive_common(
        time.elapsed_secs(),
        &frame,
        &catalog,
        &settings,
        &mut bank,
        &mut triggers,
        &mut sink,
    );
}

/// Browser Update system driving triggers, asset requests, and Web Audio bus playback.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
pub fn drive_web_audio(
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    asset_server: Res<AssetServer>,
    blobs: Res<Assets<super::decode::OggBlobAsset>>,
    mut bank: ResMut<AudioBank>,
    mut triggers: ResMut<AudioTriggers>,
    mut backend: NonSendMut<WebAudioBackend>,
) {
    let gains = gains_from_settings(&settings);
    let mut sink = PlaySink::Web {
        backend: &mut backend,
    };
    drive_common(
        time.elapsed_secs(),
        &frame,
        &catalog,
        &settings,
        &mut bank,
        &mut triggers,
        &mut sink,
    );
    let user_gesture =
        keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some();
    backend.update(gains, user_gesture, &asset_server, &blobs, &mut bank);
}

fn gains_from_settings(settings: &SettingsState) -> BusGains {
    BusGains {
        master: settings.master_volume,
        ambient: settings.ambient_volume,
        sfx: settings.sfx_volume,
        voice: settings.voice_volume,
        muted: settings.muted,
    }
}

fn drive_common(
    now: f32,
    frame: &GameFrame,
    catalog: &GameCatalog,
    settings: &SettingsState,
    bank: &mut AudioBank,
    triggers: &mut AudioTriggers,
    sink: &mut PlaySink<'_>,
) {
    sink.sync_gains(gains_from_settings(settings));

    if let Some(region_key) = frame.region_id.and_then(preview_region_key)
        && triggers.current_region.as_deref() != Some(region_key)
    {
        triggers.current_region = Some(region_key.to_owned());
        sink.play_ambient(bank, region_key);
    }

    let profile = frame.entities.iter().find(|row| row.local).map_or_else(
        || crate::game::roster::selected(&settings.appearance),
        |row| crate::game::roster::visible(row.appearance, true, settings),
    );
    let changed = triggers.voice_profile != profile.voice;
    triggers.voice_profile = &profile.voice;
    let locale_code = settings.active_locale().code();
    if changed || settings.locale_changed_seq != triggers.last_locale_seq {
        triggers.last_locale_seq = settings.locale_changed_seq;
        trigger_voice_event("greeting", locale_code, now, bank, triggers, sink);
    }

    let (listener_x_cm, listener_z_cm, listener_yaw) = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map_or((0.0, 0.0, 0.0), |local| {
            (local.draw_x_cm, local.draw_z_cm, local.facing_radians)
        });

    let mut pending_victory = frame.experience > triggers.last_experience;
    triggers.last_experience = frame.experience;

    let mut wildlife_candidates: Vec<(String, f32, f32)> = Vec::new();
    let active_keys: Vec<(u64, u64)> = frame
        .entities
        .iter()
        .map(|e| (e.id, e.generation))
        .collect();
    triggers.seen.retain(|key, _| active_keys.contains(key));

    for entity in &frame.entities {
        let key = (entity.id, entity.generation);
        let prev = triggers.seen.insert(
            key,
            SeenEntity {
                action_seq: entity.action_seq,
                action: entity.action,
                life: entity.life,
                hp: entity.hp,
            },
        );
        let Some(def_id) = catalog.0.definition_id(entity.content_ref) else {
            continue;
        };
        let (gain, pan) = if entity.local {
            (1.0, 0.0)
        } else {
            let dx_m = (entity.draw_x_cm - listener_x_cm) * 0.01;
            let dz_m = (entity.draw_z_cm - listener_z_cm) * 0.01;
            spatial_gain_and_pan(dx_m, dz_m, listener_yaw)
        };

        if let Some(prev) = prev {
            handle_entity_transitions(
                entity,
                prev,
                frame.target,
                def_id.kind,
                def_id.key,
                gain,
                pan,
                locale_code,
                now,
                bank,
                triggers,
                sink,
                &mut pending_victory,
            );
        }

        if def_id.kind == DefinitionKind::Creature
            && entity.life == EntityLife::Live
            && !entity.local
        {
            let dx_m = (entity.draw_x_cm - listener_x_cm) * 0.01;
            let dz_m = (entity.draw_z_cm - listener_z_cm) * 0.01;
            if dx_m.hypot(dz_m) <= WILDLIFE_CALL_MAX_M && gain > 0.02 {
                wildlife_candidates.push((def_id.key.to_owned(), gain, pan));
            }
        }
    }

    if pending_victory {
        trigger_voice_event("victory", locale_code, now, bank, triggers, sink);
    }

    if !wildlife_candidates.is_empty() && now >= triggers.next_wildlife_call_at {
        let idx = ((triggers.next_unit_f32() * wildlife_candidates.len() as f32) as usize)
            % wildlife_candidates.len();
        let (ref species_key, gain, pan) = wildlife_candidates[idx];
        play_entity_sfx(
            bank,
            sink,
            species_key,
            "call",
            gain * WILDLIFE_CALL_GAIN,
            pan,
        );
        triggers.next_wildlife_call_at =
            now + WILDLIFE_CALL_MIN_S + triggers.next_unit_f32() * WILDLIFE_CALL_SPAN_S;
    }

    if settings.periodic_barks
        && frame.status == ClientStatus::Active
        && now >= triggers.next_idle_bark_at
    {
        if trigger_voice_event("idle", locale_code, now, bank, triggers, sink) {
            triggers.next_idle_bark_at =
                now + IDLE_BARK_MIN_S + triggers.next_unit_f32() * IDLE_BARK_SPAN_S;
        } else {
            triggers.next_idle_bark_at = now + 6.0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_entity_transitions(
    entity: &RenderEntity,
    prev: SeenEntity,
    frame_target: Option<(u64, u64)>,
    kind: DefinitionKind,
    entity_key: &str,
    gain: f32,
    pan: f32,
    locale_code: &str,
    now: f32,
    bank: &mut AudioBank,
    triggers: &mut AudioTriggers,
    sink: &mut PlaySink<'_>,
    pending_victory: &mut bool,
) {
    let seq_advanced = entity.action_seq != prev.action_seq;
    if seq_advanced && entity.action == ACTION_SHOOT {
        let wp = weapon_profile(entity.weapon_id);
        play_weapon_sfx(bank, sink, wp.key, "shot", gain, pan);
        if entity.local {
            trigger_voice_event("combat", locale_code, now, bank, triggers, sink);
        }
    } else if seq_advanced && entity.action == ACTION_DUAL_ATTACK {
        let wp = weapon_profile(entity.weapon_id);
        play_weapon_sfx(bank, sink, wp.key, "shot", gain, pan);
        play_entity_sfx(bank, sink, entity_key, "attack", gain, pan);
        if entity.local {
            trigger_voice_event("combat", locale_code, now, bank, triggers, sink);
        }
    } else if seq_advanced && entity.action == ACTION_RELOAD {
        let wp = weapon_profile(entity.weapon_id);
        play_weapon_sfx(bank, sink, wp.key, "reload", gain, pan);
    } else if entity.action == ACTION_STRIKE && prev.action != ACTION_STRIKE {
        play_entity_sfx(bank, sink, entity_key, "attack", gain, pan);
    }

    if entity.life == EntityLife::Defeated && prev.life != EntityLife::Defeated {
        play_entity_sfx(bank, sink, entity_key, "death", gain, pan);
        if kind == DefinitionKind::Creature && frame_target == Some((entity.id, entity.generation))
        {
            *pending_victory = true;
        }
    }

    if entity.local {
        if entity.action == ACTION_MOUNTING && prev.action != ACTION_MOUNTING {
            trigger_voice_event("mount", locale_code, now, bank, triggers, sink);
        }
        if entity.hp < prev.hp && entity.life == EntityLife::Live {
            trigger_voice_event("hurt", locale_code, now, bank, triggers, sink);
        }
    }
}

fn play_entity_sfx(
    bank: &mut AudioBank,
    sink: &mut PlaySink<'_>,
    entity_key: &str,
    event: &str,
    gain: f32,
    pan: f32,
) {
    if gain <= 0.005 {
        return;
    }
    let Some(entry) = bank.sfx_for_entity(entity_key, event).cloned() else {
        return;
    };
    sink.play_sfx(bank, &entry.id, &entry.path, gain, pan);
}

fn play_weapon_sfx(
    bank: &mut AudioBank,
    sink: &mut PlaySink<'_>,
    weapon_key: &str,
    event: &str,
    gain: f32,
    pan: f32,
) {
    if gain <= 0.005 {
        return;
    }
    let Some(entry) = bank.weapon_sfx(weapon_key, event).cloned() else {
        return;
    };
    sink.play_sfx(bank, &entry.id, &entry.path, gain, pan);
}

fn trigger_voice_event(
    event: &'static str,
    locale_code: &str,
    now: f32,
    bank: &mut AudioBank,
    triggers: &mut AudioTriggers,
    sink: &mut PlaySink<'_>,
) -> bool {
    if !triggers.can_bark(event, now) {
        return false;
    }
    let candidates: Vec<(String, String)> = bank
        .voices_for(triggers.voice_profile, locale_code, event)
        .into_iter()
        .map(|entry| (entry.id.clone(), entry.path.clone()))
        .collect();
    if candidates.is_empty() {
        return false;
    }
    let idx = triggers.next_bark_index(event, candidates.len());
    let (ref id, ref path) = candidates[idx];
    sink.play_voice(bank, id, path);
    triggers.mark_barked(event, now);
    true
}
