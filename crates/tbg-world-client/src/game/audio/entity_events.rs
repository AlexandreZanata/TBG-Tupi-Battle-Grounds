//! Sounds that start on an action edge of a presented entity: reload, windup, charge, mounting, equip.

use std::collections::HashMap;

use bevy::math::Vec2;
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::{emit::Emitter, moment_events::MomentLog, profile::is_boss};
use crate::game::{
    GameCatalog, GameFrame, RenderEntity,
    mount_profile::weapon_profile,
    sync::{ACTION_DISMOUNTING, ACTION_DUAL_ATTACK, ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT},
};

const ACTION_WINDUP: u8 = 2;
const ACTION_CHARGE: u8 = 3;
/// A flickering aim does not re-ready the weapon more often than this.
const READY_GAP_S: f32 = 2.5;
/// Slower than this the body is at rest.
const RESTING_MPS: f32 = 0.15;
/// A mini-boss winding up this close is worth a spoken warning.
const DANGER_RADIUS_M: f32 = 16.0;

#[derive(Clone, Copy)]
struct Seen {
    content_ref: u16,
    action_seq: u16,
    action: u8,
    weapon_id: u8,
    life: EntityLife,
    aiming: bool,
    ready_after: f32,
    resting_since: f32,
    stamp: u32,
}

/// What each visible lifetime was doing on the previous frame. A lifetime that leaves the
/// view is forgotten, so its return is a first sighting and replays nothing.
#[derive(Default)]
pub(super) struct EntityMemory {
    seen: HashMap<(u64, u64), Seen>,
    stamp: u32,
}

impl EntityMemory {
    pub(super) fn clear(&mut self) {
        self.seen.clear();
    }

    /// Seconds this lifetime has stood still, if it is known and resting.
    pub(super) fn resting_for(&self, key: (u64, u64), now: f32) -> Option<f32> {
        self.seen.get(&key).map(|seen| now - seen.resting_since)
    }
}

/// The audio identity of a catalog definition: people share one, animals keep their species.
pub(super) fn sound_key(kind: DefinitionKind, key: &str) -> &str {
    match kind {
        DefinitionKind::Rider | DefinitionKind::Farmer => "human",
        _ => key,
    }
}

pub(super) fn position(entity: &RenderEntity) -> Vec2 {
    Vec2::new(entity.draw_x_cm, entity.draw_z_cm) * 0.01
}

/// Compare every presented entity with its previous frame and play what just started.
/// Remote rows carry the interpolated action, so these edges follow the displayed timeline.
pub(super) fn scan(
    frame: &GameFrame,
    catalog: &GameCatalog,
    memory: &mut EntityMemory,
    moments: &mut MomentLog,
    emitter: &mut Emitter<'_, '_>,
    barks: &mut Vec<&'static str>,
    now: f32,
) {
    memory.stamp = memory.stamp.wrapping_add(1);
    let stamp = memory.stamp;
    for entity in &frame.entities {
        let Some(definition) = catalog.0.definition_id(entity.content_ref) else {
            continue;
        };
        let key = (entity.id, entity.generation);
        let prior = memory.seen.get(&key).copied();
        let moving = entity.travel.velocity_mps.length() > RESTING_MPS || entity.action != 0;
        let mut seen = Seen {
            content_ref: entity.content_ref,
            action_seq: entity.action_seq,
            action: entity.action,
            weapon_id: entity.weapon_id,
            life: entity.life,
            aiming: entity.rider.aim.is_some(),
            ready_after: prior.map_or(now, |p| p.ready_after),
            resting_since: match prior {
                Some(p) if !moving => p.resting_since,
                _ => now,
            },
            stamp,
        };
        if let Some(prior) = prior {
            edges(
                entity,
                definition.kind,
                definition.key,
                prior,
                &mut seen,
                moments,
                emitter,
                barks,
                now,
            );
        }
        memory.seen.insert(key, seen);
    }
    memory.seen.retain(|_, seen| seen.stamp == stamp);
}

#[allow(clippy::too_many_arguments)]
fn edges(
    entity: &RenderEntity,
    kind: DefinitionKind,
    entity_key: &str,
    prior: Seen,
    seen: &mut Seen,
    moments: &mut MomentLog,
    emitter: &mut Emitter<'_, '_>,
    barks: &mut Vec<&'static str>,
    now: f32,
) {
    let at = position(entity);
    let started = |action: u8| entity.action == action && prior.action != action;
    let voice = sound_key(kind, entity_key);
    if started(ACTION_WINDUP) {
        // A charge announces itself. Species without a windup sound use their call.
        emitter.entity(voice, &["windup", "call"], "", at, 1.0);
        let near = emitter
            .listener
            .is_some_and(|listener| listener.at.distance(at) <= DANGER_RADIUS_M);
        if kind == DefinitionKind::Creature && is_boss(entity_key) && near {
            barks.push("danger");
        }
    }
    if started(ACTION_CHARGE) {
        emitter.entity(voice, &["attack"], "", at, 1.0);
    }
    if started(ACTION_MOUNTING) {
        emitter.entity("rider", &["mount"], "", at, 1.0);
        if entity.local {
            barks.push("mount");
        }
    }
    if started(ACTION_DISMOUNTING) {
        emitter.entity("rider", &["dismount"], "", at, 1.0);
        if entity.local {
            barks.push("dismount");
        }
    }
    if matches!(kind, DefinitionKind::Mount | DefinitionKind::Rider) {
        weapon_edges(entity, prior, seen, moments, emitter, barks, now);
    }
}

/// Shot expectation, reload, equip and ready of a body that carries a ranged weapon.
fn weapon_edges(
    entity: &RenderEntity,
    prior: Seen,
    seen: &mut Seen,
    moments: &mut MomentLog,
    emitter: &mut Emitter<'_, '_>,
    barks: &mut Vec<&'static str>,
    now: f32,
) {
    let at = position(entity);
    let seq_advanced = entity.action_seq != prior.action_seq;
    let shooting = matches!(entity.action, ACTION_SHOOT | ACTION_DUAL_ATTACK);
    let weapon = weapon_profile(entity.weapon_id).key;
    if seq_advanced && shooting {
        // The report itself waits for the visible muzzle release (moment_events).
        moments.expect_shot(
            (entity.id, entity.generation),
            entity.action_seq,
            entity.weapon_id,
            now,
        );
        if entity.local {
            barks.push("combat");
        }
    } else if entity.action == ACTION_RELOAD
        && (prior.action != ACTION_RELOAD || seq_advanced)
        && crate::game::presentation::profile::for_weapon(entity.weapon_id).voice_reload_start
    {
        // A profile whose reload steps sound on their own markers skips the composite cue.
        emitter.weapon(weapon, "reload", at, 1.0);
    }
    let same_body = prior.content_ref == entity.content_ref
        && prior.life == EntityLife::Live
        && entity.life == EntityLife::Live;
    if same_body && prior.weapon_id != entity.weapon_id {
        emitter.weapon(weapon, "equip", at, 1.0);
    }
    if seen.aiming && !prior.aiming && !shooting && now >= prior.ready_after {
        seen.ready_after = now + READY_GAP_S;
        emitter.weapon(weapon, "ready", at, 1.0);
    }
}
