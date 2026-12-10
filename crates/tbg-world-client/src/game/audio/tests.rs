//! Unit tests for the pure-Rust audio mixer, spatial panner, manifest resolver, and OGG decoder.

use std::sync::Arc;

use bevy::math::Vec2;

use super::{
    decode::{AudioBank, AudioClip, TARGET_SAMPLE_RATE, decode_ogg_bytes},
    mixer::{BusGains, MixerEngine},
    profile::{MAX_ACTIVE_SFX, SfxShape, hear, right_of_yaw},
};

fn synth_mono_clip(seconds: f32, value: f32) -> Arc<AudioClip> {
    let frames = (TARGET_SAMPLE_RATE as f32 * seconds) as usize;
    Arc::new(AudioClip {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        samples: Arc::from(vec![value; frames]),
    })
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

#[test]
fn mixer_crossfade_and_voice_ducking_stay_bounded() {
    let mut mixer = MixerEngine::new();
    mixer.set_gains(BusGains {
        master: 1.0,
        ambient: 0.8,
        sfx: 0.9,
        voice: 0.9,
        dialogue: 0.9,
        muted: false,
    });

    let amb_a = synth_mono_clip(1.0, 0.4);
    let amb_b = synth_mono_clip(1.0, -0.4);
    mixer.set_ambient("amb_a", amb_a);
    assert!(!mixer.is_crossfading());
    assert_eq!(mixer.active_ambient_id(), Some("amb_a"));

    mixer.set_ambient("amb_b", amb_b);
    assert!(mixer.is_crossfading());
    assert_eq!(mixer.active_ambient_id(), Some("amb_b"));

    // Play a centered voice bark and high-energy SFX to test ducking + soft limiter saturation bounds.
    let voice = synth_mono_clip(0.5, 0.9);
    let sfx = synth_mono_clip(0.25, 0.95);
    mixer.play_shaped(sfx, SfxShape::plain(1.4, 0.2));
    mixer.play_voice(voice);

    let mut out = vec![0.0_f32; 4800 * 2]; // 100 ms stereo
    mixer.render_interleaved(&mut out);

    assert!(mixer.current_duck_factor() < 0.70);
    for &sample in &out {
        assert!(sample.is_finite());
        assert!((-1.0..=1.0).contains(&sample));
    }

    // Muted bus must produce exact digital silence.
    mixer.set_gains(BusGains {
        muted: true,
        ..BusGains::default()
    });
    mixer.render_interleaved(&mut out);
    assert!(rms(&out) == 0.0);
}

#[test]
fn spatial_attenuation_and_pan_respect_distance_cutoff() {
    const REACH_M: f32 = 28.0;
    // A listener facing +Z has its right ear toward -X.
    let right = right_of_yaw(0.0);
    let near = hear(Vec2::ZERO, right, REACH_M);
    assert!((near.gain - 1.0).abs() < 0.01);
    assert!(near.pan.abs() < 0.01);

    let mid = hear(Vec2::new(14.0, 0.0), right, REACH_M);
    assert!(mid.gain > 0.1 && mid.gain < 0.5);

    let far = hear(Vec2::new(REACH_M, 0.0), right, REACH_M);
    assert_eq!((far.gain, far.pan), (0.0, 0.0));

    // Opposite lateral offsets must produce opposite stereo pan signs bounded inside [-0.85, 0.85].
    let pan_a = hear(Vec2::new(6.0, 0.0), right, REACH_M).pan;
    let pan_b = hear(Vec2::new(-6.0, 0.0), right, REACH_M).pan;
    assert!(pan_a < 0.0 && pan_b > 0.0);
    assert!(pan_a.abs() <= 0.85 && pan_b.abs() <= 0.85);
}

#[test]
fn a_full_pool_keeps_shots_and_roars_and_drops_extra_footsteps() {
    let mut mixer = MixerEngine::new();
    let shaped = |priority: u8, gain: f32| SfxShape {
        priority,
        ..SfxShape::plain(gain, 0.0)
    };
    for _ in 0..MAX_ACTIVE_SFX - 1 {
        mixer.play_shaped(synth_mono_clip(0.5, 0.1), shaped(25, 0.4));
    }
    mixer.play_shaped(synth_mono_clip(0.5, 0.1), shaped(90, 0.2));
    assert_eq!(mixer.active_sfx_priorities().len(), MAX_ACTIVE_SFX);

    // Every voice is busy: another footstep may only replace a footstep.
    mixer.play_shaped(synth_mono_clip(0.5, 0.1), shaped(25, 0.9));
    // A roar takes a footstep's voice, never the shot's.
    mixer.play_shaped(synth_mono_clip(0.5, 0.1), shaped(85, 0.3));
    let priorities = mixer.active_sfx_priorities();
    assert_eq!(priorities.len(), MAX_ACTIVE_SFX);
    assert_eq!(priorities.iter().filter(|p| **p == 90).count(), 1);
    assert_eq!(priorities.iter().filter(|p| **p == 85).count(), 1);

    // When only important sounds play, a footstep is the one that is dropped.
    let mut busy = MixerEngine::new();
    for _ in 0..MAX_ACTIVE_SFX {
        busy.play_shaped(synth_mono_clip(0.5, 0.1), shaped(90, 0.5));
    }
    busy.play_shaped(synth_mono_clip(0.5, 0.1), shaped(25, 1.0));
    assert!(busy.active_sfx_priorities().iter().all(|p| *p == 90));
}

#[test]
fn pitch_variation_changes_duration_and_the_distance_filter_dulls_without_clipping() {
    let frames_until_silent = |rate: f32| {
        let mut mixer = MixerEngine::new();
        mixer.play_shaped(
            synth_mono_clip(0.1, 0.5),
            SfxShape {
                rate,
                ..SfxShape::plain(1.0, 0.0)
            },
        );
        let mut out = vec![0.0_f32; 9_600 * 2];
        mixer.render_interleaved(&mut out);
        out.chunks_exact(2).filter(|frame| frame[0] != 0.0).count()
    };
    // 4,800 source frames last longer at a lower pitch and shorter at a higher one.
    assert_eq!(frames_until_silent(1.0), 4_800);
    assert!((frames_until_silent(0.94) as i32 - 5_106).abs() <= 2);
    assert!((frames_until_silent(1.06) as i32 - 4_528).abs() <= 2);

    // An alternating full-band signal is strongly attenuated by a far source's low-pass.
    let frames = TARGET_SAMPLE_RATE as usize / 10;
    let bright: Vec<f32> = (0..frames)
        .map(|i| if i % 2 == 0 { 0.6 } else { -0.6 })
        .collect();
    let clip = Arc::new(AudioClip {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        samples: Arc::from(bright),
    });
    let level = |cutoff_hz: f32| {
        let mut mixer = MixerEngine::new();
        mixer.play_shaped(
            clip.clone(),
            SfxShape {
                cutoff_hz,
                ..SfxShape::plain(1.0, 0.0)
            },
        );
        let mut out = vec![0.0_f32; frames * 2];
        mixer.render_interleaved(&mut out);
        assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        rms(&out)
    };
    assert!(level(3_000.0) < level(f32::MAX) * 0.05);
}

#[test]
fn variants_resolve_by_family_surface_and_weapon_without_borrowing_another_shot() {
    let manifest = r#"{
      "schema_version": 2,
      "assets": [
        { "id": "raptor_call_01", "path": "a.ogg", "category": "sfx", "class": "creature", "entity_key": "raptor", "event": "call" },
        { "id": "raptor_call_02", "path": "b.ogg", "category": "sfx", "class": "creature", "entity_key": "raptor", "event": "call", "gain": 0.8, "priority": 70, "max_distance_m": 30 },
        { "id": "human_step_grass_01", "path": "c.ogg", "category": "sfx", "class": "footstep", "entity_key": "human", "event": "step", "surface": "grass" },
        { "id": "human_step_grass_02", "path": "d.ogg", "category": "sfx", "class": "footstep", "entity_key": "human", "event": "step", "surface": "grass" },
        { "id": "human_step_dirt_01", "path": "e.ogg", "category": "sfx", "class": "footstep", "entity_key": "human", "event": "step", "surface": "dirt" },
        { "id": "musket_shot_01", "path": "f.ogg", "category": "sfx", "class": "weapon", "entity_key": "mosquete-cacador-alfa", "event": "shot" },
        { "id": "weapon_equip_01", "path": "g.ogg", "category": "sfx", "class": "weapon", "entity_key": "weapon", "event": "equip" }
      ]
    }"#;
    let mut bank = AudioBank::default();
    assert_eq!(bank.parse_manifest_str(manifest), Ok(7));
    let ids = |variants: Vec<usize>| -> Vec<String> {
        variants
            .into_iter()
            .filter_map(|index| bank.entry(index).map(|entry| entry.id.clone()))
            .collect()
    };
    // The starter mount is a raptor and inherits both family variants.
    assert_eq!(
        ids(bank.sfx_variants("starter-mount", "call", "")),
        ["raptor_call_01", "raptor_call_02"]
    );
    let tuned = bank.sfx_for_entity("raptor", "call").map(|e| e.gain);
    assert_eq!(tuned, Some(1.0));
    let second = bank.entry(1).expect("second variant");
    assert_eq!(
        (second.gain, second.priority, second.max_distance_m),
        (0.8, Some(70), Some(30.0))
    );
    // A footstep uses its ground, and any ground it has when that one is not recorded.
    assert_eq!(
        ids(bank.sfx_variants("human", "step", "grass")),
        ["human_step_grass_01", "human_step_grass_02"]
    );
    assert_eq!(
        ids(bank.sfx_variants("human", "step", "dirt")),
        ["human_step_dirt_01"]
    );
    assert_eq!(bank.sfx_variants("human", "step", "water").len(), 3);
    assert!(bank.sfx_variants("human", "run_step", "grass").is_empty());
    // Handling sounds may come from the shared set. A shot is never borrowed.
    assert_eq!(
        ids(bank.weapon_variants("besta-tupi", "equip")),
        ["weapon_equip_01"]
    );
    assert!(bank.weapon_variants("besta-tupi", "shot").is_empty());
    assert_eq!(
        bank.weapon_variants("mosquete-cacador-alfa", "shot").len(),
        1
    );
}

#[test]
fn manifest_parses_and_resolves_species_and_locales() {
    let sample_json = r#"{
      "schema_version": 1,
      "assets": [
        { "id": "ambient_outpost", "path": "ambient/outpost.ogg", "category": "ambient", "region_key": "capital", "event": "loop" },
        { "id": "sfx_carno_atk", "path": "sfx/creatures/carno_atk.ogg", "category": "sfx", "entity_key": "carnotaurus", "event": "attack" },
        { "id": "sfx_raptor_atk", "path": "sfx/creatures/raptor_atk.ogg", "category": "sfx", "entity_key": "raptor", "event": "attack" },
        { "id": "sfx_carabina_shot", "path": "sfx/weapons/carabina.ogg", "category": "sfx", "entity_key": "carabina-explorador", "event": "shot" },
        { "id": "sfx_reload", "path": "sfx/weapons/reload.ogg", "category": "sfx", "entity_key": "weapon", "event": "reload" },
        { "id": "voice_pt_1", "path": "voices/explorer_default/pt_br/idle_01.ogg", "category": "voice", "character_id": "explorer_default", "locale": "pt-BR", "event": "idle" },
        { "id": "voice_en_1", "path": "voices/explorer_default/en_us/idle_01.ogg", "category": "voice", "character_id": "explorer_default", "locale": "en-US", "event": "idle" }
      ]
    }"#;

    let mut bank = AudioBank::default();
    let count = bank
        .parse_manifest_str(sample_json)
        .expect("valid manifest");
    assert_eq!(count, 7);

    assert_eq!(
        bank.ambient_for_region("outer-forest")
            .map(|e| e.id.as_str()),
        Some("ambient_outpost")
    );
    assert_eq!(
        bank.sfx_for_entity("carnotaurus-crimson", "attack")
            .map(|e| e.id.as_str()),
        Some("sfx_carno_atk")
    );
    assert_eq!(
        bank.sfx_for_entity("starter-mount", "attack")
            .map(|e| e.id.as_str()),
        Some("sfx_raptor_atk")
    );
    assert_eq!(
        bank.weapon_sfx("carabina-explorador", "shot")
            .map(|e| e.id.as_str()),
        Some("sfx_carabina_shot")
    );
    assert_eq!(
        bank.weapon_sfx("besta-tupi", "reload")
            .map(|e| e.id.as_str()),
        Some("sfx_reload")
    );
    assert_eq!(
        bank.voices_for("explorer_default", "pt-BR", "idle").len(),
        1
    );
    assert_eq!(
        bank.voices_for("explorer_default", "en-US", "idle").len(),
        1
    );
}

#[test]
fn ogg_decoder_handles_corrupt_bytes_without_panicking() {
    assert!(decode_ogg_bytes(b"not a valid ogg vorbis payload").is_none());
    assert!(decode_ogg_bytes(&[]).is_none());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn registered_frontier_wildlife_and_biome_cues_decode() {
    let mut bank = AudioBank::default();
    bank.load_from_asset_root(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    for region in ["river-basin", "ancient-highlands"] {
        let cue = bank.ambient_for_region(region).unwrap();
        assert_eq!(cue.region_key, region);
        let id = cue.id.clone();
        assert!(bank.load_clip(&id).is_some());
    }
    for key in [
        "terror-bird",
        "terror-bird-alpha",
        "irritator",
        "irritator-alpha",
        "megatherium",
        "megatherium-alpha",
    ] {
        let steps = (!key.starts_with("terror-bird")).then_some("step");
        for event in ["attack", "call", "death"].into_iter().chain(steps) {
            let cue = bank.sfx_for_entity(key, event).unwrap();
            // A variant may be authored for the exact form or shared by its species family.
            assert!(key.starts_with(cue.entity_key.as_str()));
            let id = cue.id.clone();
            let clip = bank.load_clip(&id).unwrap();
            assert_eq!(clip.sample_rate, TARGET_SAMPLE_RATE);
            assert!(clip.samples.iter().any(|sample| sample.abs() > 0.01));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn frontier_arsenal_has_six_distinct_decodable_spatial_cues() {
    let mut bank = AudioBank::default();
    bank.load_from_asset_root(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    let mut ids = std::collections::BTreeSet::new();
    for weapon in [
        "pistola-silex-dupla",
        "arco-longo-ipe",
        "mosquete-cacador-alfa",
    ] {
        for event in ["shot", "reload"] {
            let cue = bank.weapon_sfx(weapon, event).unwrap();
            assert_eq!(cue.entity_key, weapon);
            let id = cue.id.clone();
            assert!(ids.insert(id.clone()));
            let clip = bank.load_clip(&id).unwrap();
            assert_eq!((clip.channels, clip.sample_rate), (1, TARGET_SAMPLE_RATE));
            assert!(rms(&clip.samples) > 0.01);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn c022_dialogue_epoch_rejects_a_decode_after_skip_and_uses_its_own_bus() {
    let mut mixer = MixerEngine::new();
    let clip = synth_mono_clip(0.5, 0.5);
    let first = mixer.next_dialogue();
    let current = mixer.next_dialogue();
    let mut samples = [0.0; 1024];
    mixer.play_dialogue(first, clip.clone(), 1.0, -0.8);
    mixer.render_interleaved(&mut samples);
    assert!(samples.iter().all(|&sample| sample == 0.0));

    mixer.play_dialogue(current, clip, 1.0, -0.8);
    mixer.render_interleaved(&mut samples);
    assert!(
        samples
            .chunks_exact(2)
            .any(|pair| pair[0].abs() > pair[1].abs())
    );
    mixer.set_gains(BusGains {
        dialogue: 0.,
        ..BusGains::default()
    });
    mixer.render_interleaved(&mut samples);
    assert!(samples.iter().all(|&sample| sample == 0.0));
}
