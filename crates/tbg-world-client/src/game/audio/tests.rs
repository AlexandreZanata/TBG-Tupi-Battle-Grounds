//! Unit tests for the pure-Rust audio mixer, spatial panner, manifest resolver, and OGG decoder.

use std::sync::Arc;

use super::{
    decode::{AudioBank, AudioClip, TARGET_SAMPLE_RATE, decode_ogg_bytes},
    mixer::{BusGains, MAX_HEARING_DISTANCE_M, MixerEngine, spatial_gain_and_pan},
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
    mixer.play_sfx(sfx, 1.4, 0.2);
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
    let (near_gain, near_pan) = spatial_gain_and_pan(0.0, 0.0, 0.0);
    assert!((near_gain - 1.0).abs() < 0.01);
    assert!(near_pan.abs() < 0.01);

    let (mid_gain, _) = spatial_gain_and_pan(14.0, 0.0, 0.0);
    assert!(mid_gain > 0.1 && mid_gain < 0.5);

    let (far_gain, far_pan) = spatial_gain_and_pan(MAX_HEARING_DISTANCE_M, 0.0, 0.0);
    assert_eq!(far_gain, 0.0);
    assert_eq!(far_pan, 0.0);

    // Opposite lateral offsets must produce opposite stereo pan signs bounded inside [-0.85, 0.85].
    let (_, pan_a) = spatial_gain_and_pan(6.0, 0.0, 0.0);
    let (_, pan_b) = spatial_gain_and_pan(-6.0, 0.0, 0.0);
    assert!(pan_a * pan_b < 0.0);
    assert!(pan_a.abs() <= 0.85 && pan_b.abs() <= 0.85);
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
            assert_eq!(cue.entity_key, key);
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
