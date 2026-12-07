//! Crossfade weapon layers and map each authored stroke onto the authoritative weapon timeline.

use super::LAYERED_WEIGHT;
use crate::assets::AnimationBinding;
use crate::game::{
    GameCatalog, GameFrame,
    avatar::AvatarTarget,
    sync::{ACTION_DUAL_ATTACK, ACTION_RELOAD, ACTION_SHOOT},
};
use bevy::animation::graph::AnimationNodeIndex;
use tbg_world_protocol::UNARMED_SLOT;

/// The weapon layer a rider plays: 0 aim, 1 release, 2 reload. A rider who holds no weapon (the
/// claw slot, `UNARMED_SLOT`) fights through the dinosaur and keeps both hands on the saddle, so
/// no stroke is ever drawn for it.
fn layer(action: u8, weapon_id: u8, aiming: bool) -> Option<usize> {
    if weapon_id == UNARMED_SLOT {
        return None;
    }
    match action {
        ACTION_SHOOT | ACTION_DUAL_ATTACK => Some(1),
        ACTION_RELOAD => Some(2),
        _ if aiming => Some(0),
        _ => None,
    }
}

#[derive(Default)]
pub(in crate::game) struct WeaponLayers {
    weights: [f32; 3],
    phases: [f32; 3],
    action: Option<usize>,
    weapon_id: u8,
}

impl WeaponLayers {
    pub(super) fn advance(
        &mut self,
        target: &AvatarTarget,
        frame: &GameFrame,
        catalog: &GameCatalog,
        dt: f32,
    ) {
        self.weapon_id = target.weapon_id;
        let action = layer(target.action, target.weapon_id, target.aim_at.is_some());
        let blend = 1.0 - (-dt * 26.0).exp();
        for (i, weight) in self.weights.iter_mut().enumerate() {
            let goal = if action == Some(i) { 1.0 } else { 0.0 };
            *weight += (goal - *weight) * blend;
        }
        if let Some(i) = action {
            if self.action != action {
                self.phases[i] = 0.0;
            }
            if i == 0 {
                self.phases[i] += dt;
            } else {
                let mount = catalog.0.mount();
                let w = mount
                    .weapon_by_id(target.weapon_id)
                    .unwrap_or_else(|| mount.weapon());
                let ticks = if i == 2 {
                    w.reload_ticks()
                } else {
                    w.cooldown_ticks().saturating_sub(w.reload_ticks())
                }
                .max(1);
                let clock = self.phases[i]
                    + dt * tbg_world_core::TICKS_PER_SECOND as f32 / f32::from(ticks);
                let server = frame
                    .server_tick
                    .filter(|tick| target.local && frame.attack_ready_tick > *tick)
                    .map(|tick| frame.attack_ready_tick - tick)
                    .filter(|remaining| *remaining <= u64::from(w.cooldown_ticks()))
                    .map(|remaining| {
                        let end = if i == 2 { ticks } else { w.cooldown_ticks() };
                        (f32::from(end) - remaining as f32) / f32::from(ticks)
                    });
                // Between snapshots keep the hand moving within the current authoritative tick.
                self.phases[i] = server
                    .map_or(clock, |at| clock.clamp(at, at + 1.0 / f32::from(ticks)))
                    .clamp(0.0, 1.0);
            }
        }
        self.action = action;
    }

    pub(in crate::game) fn stroke(&self) -> Option<crate::game::ik::WeaponStroke> {
        use crate::game::ik::WeaponStroke;
        match self.action {
            Some(0) => Some(WeaponStroke::Aim(self.phases[0])),
            Some(1) => Some(WeaponStroke::Release(self.phases[1])),
            Some(2) => Some(WeaponStroke::Reload(self.phases[2])),
            _ => None,
        }
    }

    pub(in crate::game) fn reload_phase(&self) -> Option<f32> {
        (self.action == Some(2)).then_some(self.phases[2])
    }

    /// The timed action (1 shot recovery, 2 reload) and its authoritative phase.
    pub(in crate::game) fn timed_phase(&self) -> Option<(usize, f32)> {
        self.action
            .filter(|action| *action > 0)
            .map(|action| (action, self.phases[action]))
    }

    pub(in crate::game) fn sample(
        &self,
        mounted: bool,
        binding: &AnimationBinding,
        duration: impl Fn(AnimationNodeIndex) -> Option<f32>,
        out: &mut Vec<(AnimationNodeIndex, f32, f32)>,
    ) {
        let names = if mounted {
            ["ride_aim", "ride_shoot", "ride_reload"]
        } else {
            ["aim", "shoot", "reload"]
        };
        for (i, name) in names.into_iter().enumerate() {
            if self.weights[i] < 0.002 {
                continue;
            }
            if let Some(node) = binding.node(name)
                && let Some(length) = duration(node)
            {
                let at = if i == 0 {
                    self.phases[0] % length
                } else {
                    self.phases[i] * length
                };
                // A profile with its own reload arms keeps little of the generic stroke.
                let profile = if i == 2 {
                    crate::game::presentation::profile::for_weapon(self.weapon_id)
                        .reload_clip_weight
                } else {
                    1.0
                };
                out.push((
                    node,
                    self.weights[i] * LAYERED_WEIGHT * profile,
                    at.min((length - 0.001).max(0.0)),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_armed_rider_aims_shoots_and_reloads() {
        assert_eq!(layer(0, 0, true), Some(0));
        assert_eq!(layer(0, 1, false), None);
        assert_eq!(layer(ACTION_SHOOT, 2, true), Some(1));
        assert_eq!(layer(ACTION_DUAL_ATTACK, 0, false), Some(1));
        assert_eq!(layer(ACTION_RELOAD, 1, false), Some(2));
    }

    #[test]
    fn a_rider_on_the_claw_slot_never_raises_a_weapon_layer() {
        for action in [0, ACTION_SHOOT, ACTION_RELOAD, ACTION_DUAL_ATTACK] {
            for aiming in [false, true] {
                assert_eq!(
                    layer(action, UNARMED_SLOT, aiming),
                    None,
                    "action {action} aiming {aiming}"
                );
            }
        }
    }
}
