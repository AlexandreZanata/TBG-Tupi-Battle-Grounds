//! Per-frame audio driver: mixer gains, region ambience, and the event sources feeding the emitter.

use bevy::{ecs::system::SystemParam, prelude::*};
use tbg_world_core::RegionId;

use crate::game::{
    ClientStatus, GameCatalog, GameFrame, RenderEntity,
    cues::{Cue, PresentationCues},
    gateway::Gates,
    hunter_bag::HunterBagState,
    mount_profile::weapon_profile,
    scene::WorldCamera,
    settings::SettingsState,
    transit::Sounds,
};

use super::{
    barks::Barks,
    decode::AudioBank,
    emit::{Emitter, Listener},
    entity_events::{self, EntityMemory},
    hearth::HearthCrackle,
    interface_events::{self, InterfaceMemory},
    mixer::BusGains,
    moment_events::{self, MomentLog},
    portal::Portal,
    profile::right_of_yaw,
    sink::PlaySink,
    variation::Variation,
    wildlife::{self, Wildlife},
};

#[cfg(target_arch = "wasm32")]
use super::output_web::WebAudioBackend;
#[cfg(not(target_arch = "wasm32"))]
use super::{mixer::SharedMixer, native_playback::NativePlayback};

/// Weapon events decoded ahead for the local loadout so the first shot starts on its frame.
const WARMED_WEAPON_EVENTS: [&str; 14] = [
    "shot", "impact", "reload", "mech", "equip", "contact", "draw", "nock", "latch", "ramrod",
    "prime", "cock", "close", "ready",
];

/// Edge memory, cooldowns and variation state of everything the client voices.
#[derive(Resource, Default)]
pub(in crate::game) struct AudioTriggers {
    scene: (Option<RegionId>, u64),
    region: Option<String>,
    barks: Barks,
    entities: EntityMemory,
    moments: MomentLog,
    wildlife: Wildlife,
    hearth: HearthCrackle,
    portal: Portal,
    interface: InterfaceMemory,
    variation: Variation,
    warmed_weapon: Option<u8>,
    due: Vec<Cue>,
    /// The creature that last gave a wildlife call and when, so its jaw can open with the sound.
    voiced: Option<((u64, u64), f32)>,
}

impl AudioTriggers {
    pub(in crate::game) fn voiced(&self) -> Option<((u64, u64), f32)> {
        self.voiced
    }
}

/// Everything the driver reads from the presented world, identical on every backend.
#[derive(SystemParam)]
pub(in crate::game) struct AudioWorld<'w, 's> {
    time: Res<'w, Time<Real>>,
    presented: Res<'w, Time>,
    frame: Res<'w, GameFrame>,
    catalog: Res<'w, GameCatalog>,
    settings: Res<'w, SettingsState>,
    bag: Option<Res<'w, HunterBagState>>,
    camera: Query<'w, 's, &'static Transform, With<WorldCamera>>,
    cues: ResMut<'w, PresentationCues>,
    bank: ResMut<'w, AudioBank>,
    triggers: ResMut<'w, AudioTriggers>,
    /// Calls of decorative ambient animals and micro-habitat spots (ENV15).
    ambient: Option<ResMut<'w, crate::game::ambient_life::AmbientCalls>>,
    hearths: Query<'w, 's, &'static crate::game::lighting::Emitter>,
    /// The stages of travellers materializing, local and bystander (ADR-0061).
    stages: Option<ResMut<'w, Sounds>>,
    gates: Gates<'w, 's>,
    /// Chronicles notice cues (ADR-0067 §7), played through the existing interface sounds.
    chronicle: Option<ResMut<'w, crate::game::chronicles::hud::ChronicleCues>>,
}

/// Native driver: runs after `PostUpdate`, so the muzzle and contact moments of this frame
/// are heard on this frame.
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::game) fn drive_native_audio(
    mut world: AudioWorld,
    mixer: Res<SharedMixer>,
    playback: Res<NativePlayback>,
    mut last_gains: Local<Option<BusGains>>,
) {
    let gains = gains_from_settings(&world.settings);
    if *last_gains != Some(gains)
        && let Ok(mut guard) = mixer.0.lock()
    {
        guard.set_gains(gains);
        *last_gains = Some(gains);
    }
    let mut sink = PlaySink::Native {
        mixer: &mixer,
        playback: &playback,
    };
    drive(&mut world, &mut sink);
}

/// Browser driver: the same triggers, then asset requests and Web Audio bus playback.
#[cfg(target_arch = "wasm32")]
pub(in crate::game) fn drive_web_audio(
    mut world: AudioWorld,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    asset_server: Res<AssetServer>,
    blobs: Res<Assets<super::decode::OggBlobAsset>>,
    mut backend: NonSendMut<WebAudioBackend>,
) {
    let gains = gains_from_settings(&world.settings);
    let mut sink = PlaySink::Web {
        backend: &mut backend,
    };
    drive(&mut world, &mut sink);
    let user_gesture =
        keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some();
    backend.update(
        world.time.elapsed_secs(),
        gains,
        user_gesture,
        &asset_server,
        &blobs,
        &mut world.bank,
    );
}

fn gains_from_settings(settings: &SettingsState) -> BusGains {
    BusGains {
        master: settings.master_volume,
        ambient: settings.ambient_volume,
        sfx: settings.sfx_volume,
        voice: settings.voice_volume,
        dialogue: settings.dialogue_volume,
        muted: settings.muted,
    }
}

/// The local actor's position with the camera's right side: what is left on screen is heard left
/// in both the third-person and the first-person view.
fn listener(frame: &GameFrame, camera: &Query<&Transform, With<WorldCamera>>) -> Option<Listener> {
    let local = frame.entities.iter().find(|entity| entity.local)?;
    let right = camera
        .single()
        .ok()
        .map(|view| (view.rotation * Vec3::X).xz())
        .filter(|right| right.length_squared() > 0.01)
        .map_or_else(|| right_of_yaw(local.facing_radians), Vec2::normalize);
    Some(Listener {
        at: entity_events::position(local),
        right,
    })
}

fn drive(world: &mut AudioWorld, sink: &mut PlaySink<'_>) {
    let now = world.time.elapsed_secs();
    let (frame, catalog, settings) = (&*world.frame, &*world.catalog, &*world.settings);
    let AudioTriggers {
        scene,
        region,
        barks,
        entities,
        moments,
        wildlife,
        hearth,
        portal,
        interface,
        variation,
        warmed_weapon,
        due,
        voiced,
    } = &mut *world.triggers;
    let mut emitter = Emitter {
        bank: &mut *world.bank,
        sink,
        variation,
        listener: listener(frame, &world.camera),
    };

    // A new region or epoch owes nothing to the scene that was left: no edge, moment or
    // pending shot of the old view may sound in the new one.
    if *scene != (frame.region_id, frame.epoch) {
        *scene = (frame.region_id, frame.epoch);
        world.cues.clear();
        entities.clear();
        moments.clear();
    }
    let entered_region = ambience(frame, catalog, region, &mut emitter);
    let locale = settings.active_locale().code();
    let local = frame.entities.iter().find(|row| row.local);
    greet(local, settings, locale, barks, &mut emitter, now);
    warm_loadout(local, warmed_weapon, &mut emitter);

    let (mut spoken, mut shown) = (Vec::new(), Vec::new());
    entity_events::scan(
        frame,
        catalog,
        entities,
        moments,
        &mut emitter,
        &mut spoken,
        now,
    );
    due.clear();
    world.cues.take_due(world.presented.elapsed_secs(), due);
    moment_events::play(
        due,
        frame,
        catalog,
        moments,
        &mut emitter,
        &mut spoken,
        &mut shown,
        now,
    );
    moments.voice_unseen_shots(frame, &mut emitter, now);
    if let Some(caller) = wildlife::voice(frame, catalog, entities, wildlife, &mut emitter, now) {
        *voiced = Some((caller, now));
    }
    // Ambient animals sound from where they really are; their low manifest priority lets
    // every gameplay sound take a voice first.
    if let Some(calls) = world.ambient.as_deref_mut() {
        for call in calls.drain() {
            emitter.entity(call.key, call.events(), "", call.at, call.gain);
        }
    }
    if !settings.muted {
        hearth.update(frame, &world.hearths, &mut emitter, now);
        portal.hum(frame, &world.gates, &mut emitter, now);
    }
    // Every traveller's stage is heard; the queue is emptied even when nothing may sound.
    if let Some(stages) = world.stages.as_deref_mut() {
        Portal::stages(stages, &mut emitter);
    }
    let gains = interface_events::scan(
        frame,
        &world.catalog,
        world.bag.as_deref(),
        interface,
        &mut emitter,
    );
    if gains.experience {
        spoken.push("victory");
    }
    if gains.loot {
        spoken.push("loot_pickup");
    }
    if entered_region {
        spoken.push("region_enter");
    }
    for event in shown {
        emitter.interface(event);
    }
    if let Some(cues) = world.chronicle.as_deref_mut() {
        for event in cues.drain() {
            emitter.interface(event);
        }
    }
    for event in spoken {
        barks.say(event, locale, now, &mut emitter);
    }
    if settings.periodic_barks && frame.status == ClientStatus::Active {
        barks.idle(locale, now, &mut emitter);
    }
}

/// Crossfade to the ambience of the region the local actor entered.
/// Returns whether the actor arrived from another region, not from the login screen.
fn ambience(
    frame: &GameFrame,
    catalog: &GameCatalog,
    region: &mut Option<String>,
    emitter: &mut Emitter<'_, '_>,
) -> bool {
    if let Some(key) = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id))
        .map(|definition| definition.key())
        && region.as_deref() != Some(key)
    {
        let travelled = region.is_some();
        *region = Some(key.to_owned());
        emitter.sink.play_ambient(&mut *emitter.bank, key);
        return travelled;
    }
    false
}

/// Greet when the visible character's voice or the voice language changes.
fn greet(
    local: Option<&RenderEntity>,
    settings: &SettingsState,
    locale: &str,
    barks: &mut Barks,
    emitter: &mut Emitter<'_, '_>,
    now: f32,
) {
    let profile = local.map_or_else(
        || crate::game::roster::selected(&settings.appearance),
        |row| crate::game::roster::visible(row.appearance, true, settings),
    );
    let voice_changed = barks.profile != profile.voice;
    barks.profile = &profile.voice;
    if voice_changed || settings.locale_changed_seq != barks.last_locale_seq {
        barks.last_locale_seq = settings.locale_changed_seq;
        barks.say("greeting", locale, now, emitter);
    }
}

/// Decode the local weapon's sounds when it is first seen or swapped.
fn warm_loadout(
    local: Option<&RenderEntity>,
    warmed_weapon: &mut Option<u8>,
    emitter: &mut Emitter<'_, '_>,
) {
    if let Some(weapon_id) = local.map(|row| row.weapon_id)
        && *warmed_weapon != Some(weapon_id)
    {
        *warmed_weapon = Some(weapon_id);
        for event in WARMED_WEAPON_EVENTS {
            emitter.warm_weapon(weapon_profile(weapon_id).key, event);
        }
    }
}
