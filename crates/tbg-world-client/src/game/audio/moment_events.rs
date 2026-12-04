//! Sounds that start on a presented moment: muzzle release, projectile contact, footfall, hit, defeat.

use std::collections::VecDeque;

use bevy::math::{Vec2, Vec3Swizzles};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::{
    emit::Emitter,
    entity_events::{position, sound_key},
};
use crate::game::{
    GameCatalog, GameFrame, RenderEntity,
    cues::{Cue, CueKind},
    mount_profile::weapon_profile,
};

type Lifetime = (u64, u64);

/// A confirmed shot whose muzzle never appeared is voiced once after this wait. The visual
/// path launches within its pose and socket waits (0.48 s), so a healthy shot never gets here.
const SHOT_FALLBACK_S: f32 = 0.6;
/// Rapid hits on one body do not stack its pain vocal.
const HIT_VOCAL_GAP_S: f32 = 0.25;
/// A body reaches the ground this soon after its visible defeat, or never.
const BODY_FALL_WINDOW_S: f32 = 8.0;
const SADDLE_CREAK_CHANCE: f32 = 0.16;
const CLOTH_RUSTLE_CHANCE: f32 = 0.12;
const REMEMBERED_MOMENTS: usize = 64;
const IMPACT: u8 = 16;
/// First moment part of the weapon markers; `mech` (marker 0) keeps the latch's old part.
const FOLEY: u8 = 17;

struct ExpectedShot {
    shooter: Lifetime,
    seq: u16,
    weapon_id: u8,
    deadline: f32,
}

/// Which moments already sounded, and which confirmed shots still await their muzzle.
#[derive(Default)]
pub(super) struct MomentLog {
    played: VecDeque<(Lifetime, u16, u8)>,
    expected: Vec<ExpectedShot>,
    defeats: Vec<(Lifetime, f32)>,
    hit_vocals: Vec<(Lifetime, f32)>,
}

impl MomentLog {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// True the first time a `(lifetime, action sequence, sub-event)` is offered.
    fn first_time(&mut self, source: Lifetime, seq: u16, part: u8) -> bool {
        let moment = (source, seq, part);
        if self.played.contains(&moment) {
            return false;
        }
        if self.played.len() == REMEMBERED_MOMENTS {
            self.played.pop_front();
        }
        self.played.push_back(moment);
        true
    }

    pub(super) fn expect_shot(&mut self, shooter: Lifetime, seq: u16, weapon_id: u8, now: f32) {
        let known = self.played.contains(&(shooter, seq, 0))
            || self
                .expected
                .iter()
                .any(|e| e.shooter == shooter && e.seq == seq);
        if !known {
            self.expected.push(ExpectedShot {
                shooter,
                seq,
                weapon_id,
                deadline: now + SHOT_FALLBACK_S,
            });
        }
    }

    fn hit_vocal_ready(&mut self, source: Lifetime, now: f32) -> bool {
        self.hit_vocals.retain(|(_, at)| now - at < HIT_VOCAL_GAP_S);
        if self.hit_vocals.iter().any(|(key, _)| *key == source) {
            return false;
        }
        self.hit_vocals.push((source, now));
        true
    }

    /// Voice confirmed shots that produced no visible release, at the shooter's position.
    pub(super) fn voice_unseen_shots(
        &mut self,
        frame: &GameFrame,
        emitter: &mut Emitter<'_, '_>,
        now: f32,
    ) {
        let mut index = 0;
        while index < self.expected.len() {
            if now < self.expected[index].deadline {
                index += 1;
                continue;
            }
            let shot = self.expected.swap_remove(index);
            let shooter = find(frame, shot.shooter);
            if let Some(shooter) = shooter
                && self.first_time(shot.shooter, shot.seq, 0)
            {
                let weapon = weapon_profile(shot.weapon_id).key;
                emitter.weapon(weapon, "shot", position(shooter), 1.0);
            }
        }
    }
}

fn find(frame: &GameFrame, key: Lifetime) -> Option<&RenderEntity> {
    frame
        .entities
        .iter()
        .find(|entity| (entity.id, entity.generation) == key)
}

/// Play each due moment once. `barks` and `interface` collect what the local actor reacts to.
#[allow(clippy::too_many_arguments)]
pub(super) fn play(
    due: &[Cue],
    frame: &GameFrame,
    catalog: &GameCatalog,
    log: &mut MomentLog,
    emitter: &mut Emitter<'_, '_>,
    barks: &mut Vec<&'static str>,
    interface: &mut Vec<&'static str>,
    now: f32,
) {
    let local = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map(|entity| ((entity.id, entity.generation), position(entity)));
    for cue in due {
        let at = heard_at(cue, local);
        match cue.kind {
            CueKind::Shot {
                weapon_id,
                seq,
                burst,
            } => {
                log.expected
                    .retain(|e| !(e.shooter == cue.source && e.seq == seq));
                if log.first_time(cue.source, seq, burst.min(IMPACT - 1)) {
                    emitter.weapon(weapon_profile(weapon_id).key, "shot", at, 1.0);
                }
            }
            CueKind::Impact { weapon_id, seq } => {
                if log.first_time(cue.source, seq, IMPACT) {
                    emitter.weapon(weapon_profile(weapon_id).key, "impact", at, 1.0);
                }
            }
            CueKind::Foley {
                weapon_id,
                seq,
                marker,
            } => {
                let event = crate::game::presentation::profile::MARKERS.get(usize::from(marker));
                if let Some(event) = event
                    && log.first_time(cue.source, seq, FOLEY.saturating_add(marker))
                {
                    emitter.weapon(weapon_profile(weapon_id).key, event, at, 1.0);
                }
            }
            _ => body_moment(cue, at, frame, catalog, log, emitter, barks, interface, now),
        }
    }
}

/// The local actor's own weapon, steps and body stay centered on the listener. Everything
/// else, including where its projectile lands, is heard at its place in the world.
fn heard_at(cue: &Cue, local: Option<(Lifetime, Vec2)>) -> Vec2 {
    match local {
        Some((key, at)) if key == cue.source && !matches!(cue.kind, CueKind::Impact { .. }) => at,
        _ => cue.at.xz(),
    }
}

/// Moments voiced by the body they happen to. A body that already left the view stays silent.
#[allow(clippy::too_many_arguments)]
fn body_moment(
    cue: &Cue,
    at: Vec2,
    frame: &GameFrame,
    catalog: &GameCatalog,
    log: &mut MomentLog,
    emitter: &mut Emitter<'_, '_>,
    barks: &mut Vec<&'static str>,
    interface: &mut Vec<&'static str>,
    now: f32,
) {
    let Some(entity) = find(frame, cue.source) else {
        return;
    };
    let Some(definition) = catalog.0.definition_id(entity.content_ref) else {
        return;
    };
    let voice = sound_key(definition.kind, definition.key);
    match cue.kind {
        CueKind::Strike => {
            emitter.entity(voice, &["attack"], "", at, 1.0);
        }
        CueKind::Footfall { run, surface } => {
            let events: &[&str] = if run {
                &["run_step", "step"]
            } else {
                &["step"]
            };
            emitter.entity(voice, events, surface.key(), at, 1.0);
            let ridden =
                definition.kind == DefinitionKind::Mount && entity.life != EntityLife::Parked;
            let on_foot = definition.kind == DefinitionKind::Rider;
            // Tack and clothing answer some strides, never all of them.
            if ridden && emitter.variation.unit() < SADDLE_CREAK_CHANCE {
                emitter.entity("rider", &["saddle"], "", at, 1.0);
            } else if on_foot && run && emitter.variation.unit() < CLOTH_RUSTLE_CHANCE {
                emitter.entity("rider", &["cloth"], "", at, 1.0);
            }
        }
        CueKind::Hit => {
            // The killing blow is voiced by the defeat that follows it.
            if entity.life == EntityLife::Defeated {
                return;
            }
            if entity.local {
                // Under a third of its health the character says so; otherwise it just reacts.
                if u32::from(entity.hp) * 3 < u32::from(entity.max_hp) {
                    barks.push("low_health");
                }
                barks.push("hurt");
            }
            if log.hit_vocal_ready(cue.source, now) {
                emitter.entity(voice, &["hit"], "", at, 1.0);
            }
        }
        CueKind::Defeat => {
            emitter.entity(voice, &["death"], "", at, 1.0);
            log.defeats.retain(|(_, at)| now - at < BODY_FALL_WINDOW_S);
            log.defeats.push((cue.source, now));
            if definition.kind == DefinitionKind::Creature && frame.target == Some(cue.source) {
                barks.push("victory");
            }
            if entity.local {
                barks.push("death");
            }
        }
        CueKind::BodyFall => {
            // A carcass that entered the view already fallen replays its pose but makes no sound.
            let fell = log
                .defeats
                .iter()
                .position(|(key, at)| *key == cue.source && now - at < BODY_FALL_WINDOW_S);
            if let Some(index) = fell {
                log.defeats.swap_remove(index);
                emitter.entity(voice, &["bodyfall"], "", at, 1.0);
            }
        }
        CueKind::Growth => {
            if entity.local {
                interface.push("evolve");
            }
        }
        CueKind::Shot { .. } | CueKind::Impact { .. } | CueKind::Foley { .. } => {}
    }
}
