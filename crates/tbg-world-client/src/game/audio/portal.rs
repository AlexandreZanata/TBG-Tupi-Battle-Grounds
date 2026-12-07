//! The voice of the ancestral gateways (ADR-0061): the hum of a gateway that is near and the
//! stages of a traveller's materialization.
//!
//! Everything is derived from state the client already holds (the listener's position, the
//! gateway placements, the transit machine's own edges). Levels and distances are the authored
//! manifest's, proposed values until heard in the running game.

use super::emit::Emitter;
use crate::game::{ClientStatus, GameFrame, gateway::Gates, transit::Sounds};

/// The manifest key of every gateway voice and the reach of its hum, in metres.
const PORTAL_KEY: &str = "ancestral-portal";
const HUM_REACH_M: f32 = 14.0;
/// Each hum clip is 8 s of loop-ready sound. The next starts early enough that the wrap never
/// leaves a gap, whatever the frame time was and however far the mixer's per-play pitch
/// variation shortened the clip that is ending.
const HUM_PERIOD_S: f32 = 7.72;
/// Out of earshot the nearest gateway is looked for this often, not on every frame.
const RECHECK_S: f32 = 0.5;

/// Edge memory of the gateway sounds.
#[derive(Default)]
pub(super) struct Portal {
    /// When the nearest gateway's hum is due again, or when to look for one.
    hum_due: f32,
}

impl Portal {
    /// The hum of the nearest gateway, at its veil, in its biome's voice.
    pub(super) fn hum(
        &mut self,
        frame: &GameFrame,
        gates: &Gates,
        emitter: &mut Emitter<'_, '_>,
        now: f32,
    ) {
        if now < self.hum_due || frame.status != ClientStatus::Active {
            return;
        }
        let Some(listener) = emitter.listener else {
            return;
        };
        let Some((veil, look)) = gates.nearest_hum(listener.at, HUM_REACH_M) else {
            self.hum_due = now + RECHECK_S;
            return;
        };
        let event = match look {
            "city" | "sand" => "hum_city",
            "forest" => "hum_forest",
            "basin" | "frozen" => "hum_basin",
            "highlands" | "scorched" => "hum_highlands",
            _ => return,
        };
        // Scheduled from the due time, not from now, so frame jitter never accumulates.
        self.hum_due = if now - self.hum_due > HUM_PERIOD_S {
            now + HUM_PERIOD_S
        } else {
            self.hum_due + HUM_PERIOD_S
        };
        emitter.entity(PORTAL_KEY, &[event], "", veil, 1.0);
    }

    /// Voice every stage the local machine and the bystander ghosts entered this frame.
    pub(super) fn stages(sounds: &mut Sounds, emitter: &mut Emitter<'_, '_>) {
        for heard in sounds.drain() {
            // The local traveller stands at the gateway or the arrival pad: the listener itself.
            let Some(at) = heard.at.or_else(|| emitter.listener.map(|l| l.at)) else {
                continue;
            };
            emitter.entity(PORTAL_KEY, &[heard.stage.event()], "", at, 1.0);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::game::audio::{
        decode::AudioBank,
        emit::{Emitter, Listener},
        mixer::SharedMixer,
        native_playback::NativePlayback,
        profile,
        sink::PlaySink,
        variation::Variation,
    };
    use crate::game::transit::Stage;
    use bevy::math::Vec2;

    const MANIFEST: &str = include_str!("../../../../../assets/audio/manifest.json");

    fn published() -> Vec<serde_json::Value> {
        let manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
        manifest["assets"].as_array().unwrap().clone()
    }

    #[test]
    fn a_local_stage_sounds_at_the_listener_and_a_far_bystander_stage_is_inaudible() {
        let mut bank = AudioBank::default();
        bank.parse_manifest_str(MANIFEST).unwrap();
        let (mixer, (playback, heard)) = (SharedMixer::default(), NativePlayback::probe());
        let mut variation = Variation::default();
        let mut sink = PlaySink::Native {
            mixer: &mixer,
            playback: &playback,
        };
        let mut emitter = Emitter {
            bank: &mut bank,
            sink: &mut sink,
            variation: &mut variation,
            listener: Some(Listener {
                at: Vec2::new(10.0, 10.0),
                right: Vec2::X,
            }),
        };
        let mut sounds = Sounds::default();
        sounds.push(Stage::Charge, None);
        sounds.push(Stage::Dissolve, Some(Vec2::new(12.0, 10.0)));
        sounds.push(Stage::Dissolve, Some(Vec2::new(400.0, 10.0)));
        sounds.push(Stage::Abort, None);
        Portal::stages(&mut sounds, &mut emitter);
        let ids: Vec<String> = heard.try_iter().map(|r| r.heard().0).collect();
        assert_eq!(
            ids.len(),
            3,
            "the bystander 390 m away is out of earshot: {ids:?}"
        );
        assert_eq!(ids[0], "portal_charge_01");
        assert!(ids[1].starts_with("portal_dissolve_0"), "{ids:?}");
        assert_eq!(ids[2], "portal_abort_01");
        assert_eq!(sounds.drain().count(), 0, "the queue is emptied");
    }

    #[test]
    fn every_gateway_look_and_stage_has_a_published_cue() {
        let assets = published();
        let cue = |event: &str| {
            assets
                .iter()
                .any(|a| a["entity_key"] == PORTAL_KEY && a["event"] == event)
        };
        for look in ["city", "forest", "basin", "highlands"] {
            assert!(cue(&format!("hum_{look}")), "no hum for {look}");
        }
        for stage in [
            Stage::Charge,
            Stage::Dissolve,
            Stage::Absorb,
            Stage::Materialize,
            Stage::Abort,
        ] {
            assert!(cue(stage.event()), "no cue for {stage:?}");
        }
    }

    #[test]
    fn the_hum_clips_outlast_the_retrigger_period_at_every_pitch_the_mixer_may_play_them() {
        let mut bank = AudioBank::default();
        bank.parse_manifest_str(MANIFEST).unwrap();
        let mut hums = 0;
        for look in ["city", "forest", "basin", "highlands"] {
            for index in bank.sfx_variants(PORTAL_KEY, &format!("hum_{look}"), "") {
                let entry = bank.entry(index).unwrap();
                let rule = profile::propagation(entry, PORTAL_KEY);
                hums += 1;
                // The highest pitch plays the clip fastest: it must still reach the next start.
                let shortest = entry.duration_s / (1.0 + rule.pitch_jitter);
                assert!(shortest >= HUM_PERIOD_S, "{}: {shortest} s", entry.id);
                assert!(
                    HUM_PERIOD_S >= entry.duration_s - 0.3,
                    "{}: the two clips would overlap for too long",
                    entry.id
                );
                assert!(rule.max_distance_m <= HUM_REACH_M, "{}", entry.id);
            }
        }
        assert_eq!(hums, 4);
    }
}
