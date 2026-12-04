//! Evaluate a weapon profile on the authoritative stroke: the weapon's excursion, the support
//! hand's path, component travel and the markers a phase step crosses (ART-015-I05).
//!
//! The stroke phase is the authoritative action phase (`WeaponLayers`); nothing here keeps a
//! clock of its own, so a choreography is time-scaled to the server's reload, never the reverse.

use bevy::prelude::*;

use super::profile::{HandKey, Profile, Timeline, WeaponKey};
use crate::assets::ARTICULATED_JOINTS;
use crate::game::ik::WeaponStroke;

pub(in crate::game) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Piecewise-linear `(t, value)` knots, held flat outside their range.
pub(in crate::game) fn knots(knots: &[[f32; 2]], t: f32) -> f32 {
    let Some(first) = knots.first() else {
        return 0.0;
    };
    if t <= first[0] {
        return first[1];
    }
    for pair in knots.windows(2) {
        let ([t0, v0], [t1, v1]) = (pair[0], pair[1]);
        if t <= t1 {
            let span = (t1 - t0).max(1e-6);
            return v0 + (v1 - v0) * ((t - t0) / span);
        }
    }
    knots[knots.len() - 1][1]
}

/// The two keys around `t` and the eased blend between them.
fn span<K>(keys: &[K], time: impl Fn(&K) -> f32, t: f32) -> Option<(&K, &K, f32)> {
    let first = keys.first()?;
    if t <= time(first) || keys.len() == 1 {
        return Some((first, first, 0.0));
    }
    for pair in keys.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if t <= time(b) {
            let width = (time(b) - time(a)).max(1e-6);
            return Some((a, b, smooth((t - time(a)) / width)));
        }
    }
    let last = &keys[keys.len() - 1];
    Some((last, last, 0.0))
}

/// The weapon's translation (aim basis) and `(muzzle up, muzzle left, roll)` turn at `t`.
pub(in crate::game) fn excursion(keys: &[WeaponKey], t: f32) -> (Vec3, Vec3) {
    span(keys, |k| k.t, t).map_or((Vec3::ZERO, Vec3::ZERO), |(a, b, s)| {
        (a.offset.lerp(b.offset, s), a.turn.lerp(b.turn, s))
    })
}

/// A hand's keys around `t`: `(from, to, blend)`.
pub(in crate::game) fn hand_keys(keys: &[HandKey], t: f32) -> Option<(&HandKey, &HandKey, f32)> {
    span(keys, |k| k.t, t)
}

/// The rotation a `(muzzle up, muzzle left, roll)` turn adds in the aim basis.
pub(in crate::game) fn turn_rotation(turn: Vec3) -> Quat {
    Quat::from_rotation_y(turn.y) * Quat::from_rotation_x(-turn.x) * Quat::from_rotation_z(turn.z)
}

/// The weapon's excursion from its ready pose: recoil while firing, the choreography while
/// reloading. Returns `(translation, turn)` in the aim basis.
pub(in crate::game) fn weapon_motion(profile: &Profile, stroke: WeaponStroke) -> (Vec3, Vec3) {
    match stroke {
        WeaponStroke::Aim(_) => (Vec3::ZERO, Vec3::ZERO),
        WeaponStroke::Release(t) => {
            let kick = kick(t);
            let recoil = profile.recoil;
            let (offset, turn) = excursion(&profile.fire.weapon, t);
            (
                offset + Vec3::new(0.0, 0.0, -recoil.back * kick),
                turn + Vec3::new(recoil.lift * kick, 0.0, recoil.roll * kick),
            )
        }
        WeaponStroke::Reload(t) => excursion(&profile.reload.weapon, t),
    }
}

/// Share of the shot stroke the kick takes to build: the weapon leaves the aim in a few frames
/// instead of one, so neither hand jumps at the shot (ART-015 V2, continuous trajectories).
const KICK_ATTACK: f32 = 0.1;

/// The recoil's weight over the shot stroke: 0 at the shot, building to 1 at `KICK_ATTACK`,
/// then a sharp recovery that is gone by the end of the authoritative cooldown.
fn kick(t: f32) -> f32 {
    if t < KICK_ATTACK {
        return smooth(t / KICK_ATTACK);
    }
    (-7.0 * (t - KICK_ATTACK)).exp() * (1.0 - t) / (1.0 - KICK_ATTACK)
}

/// The timeline a stroke follows, with its phase, if it has one.
pub(in crate::game) fn timeline(
    profile: &Profile,
    stroke: WeaponStroke,
) -> Option<(&Timeline, f32)> {
    match stroke {
        WeaponStroke::Aim(_) => None,
        WeaponStroke::Release(t) => Some((&profile.fire, t)),
        WeaponStroke::Reload(t) => Some((&profile.reload, t)),
    }
}

/// Travel of every articulated joint (0 ready, 1 full) in `ARTICULATED_JOINTS` order.
pub(in crate::game) fn components(
    profile: &Profile,
    stroke: Option<WeaponStroke>,
) -> [f32; ARTICULATED_JOINTS.len()] {
    let mut values = [0.0; ARTICULATED_JOINTS.len()];
    match stroke {
        Some(WeaponStroke::Aim(seconds)) => {
            let draw = smooth(seconds / profile.aim_settle_s);
            for &(joint, value) in &profile.aim_components {
                values[joint] = value * draw;
            }
        }
        Some(stroke) => {
            if let Some((timeline, t)) = timeline(profile, stroke) {
                for (joint, track) in &timeline.components {
                    values[*joint] = knots(track, t).clamp(0.0, 1.0);
                }
            }
        }
        None => {}
    }
    values
}

/// How far an articulated joint's travel has moved a point riding it, in the asset frame (a
/// translating part only: the drawn string a draw hand holds).
pub(in crate::game) fn joint_travel(
    profile: &Profile,
    stroke: Option<WeaponStroke>,
    joint: usize,
) -> Vec3 {
    let value = components(profile, stroke)[joint];
    profile
        .joints
        .iter()
        .find(|(index, _)| *index == joint)
        .map_or(Vec3::ZERO, |(_, motion)| match motion {
            super::profile::JointMotion::Translate(offset) => *offset * value,
            _ => Vec3::ZERO,
        })
}

/// Markers crossed when the phase moved from `before` to `after`, as `(before, after]`.
/// A phase that went backward (a new action) crosses nothing: only forward steps sound.
pub(in crate::game) fn crossed(
    markers: &[(u8, f32)],
    before: f32,
    after: f32,
) -> impl Iterator<Item = u8> + '_ {
    markers
        .iter()
        .filter(move |(_, at)| after > before && *at > before && *at <= after)
        .map(|(marker, _)| *marker)
}

#[cfg(test)]
mod tests {
    use super::super::profile::{MARKERS, WEAPONS};
    use super::*;

    #[test]
    fn markers_sound_once_per_forward_step_at_any_frame_rate() {
        let reload = &WEAPONS.get("mosquete-cacador-alfa").reload;
        for hz in [24, 60, 144, 240] {
            let mut heard = Vec::new();
            let steps = (1.5 * hz as f32) as usize;
            let mut before = 0.0;
            for step in 1..=steps {
                let after = (step as f32 / steps as f32).min(1.0);
                heard.extend(crossed(&reload.markers, before, after));
                before = after;
            }
            let expected: Vec<u8> = reload.markers.iter().map(|m| m.0).collect();
            assert_eq!(heard, expected, "{hz} Hz");
        }
        // A repeated or restarted phase is silent.
        assert_eq!(crossed(&reload.markers, 0.5, 0.5).count(), 0);
        assert_eq!(crossed(&reload.markers, 0.9, 0.1).count(), 0);
        let cock = MARKERS.iter().position(|m| *m == "cock").unwrap() as u8;
        assert!(reload.markers.iter().any(|m| m.0 == cock));
    }

    #[test]
    fn flintlock_hammer_falls_on_the_shot_and_is_cocked_again_by_the_end_of_the_reload() {
        let profile = WEAPONS.get("carabina-explorador");
        let hammer = ARTICULATED_JOINTS
            .iter()
            .position(|j| *j == "flint_hammer")
            .unwrap();
        assert_eq!(
            components(profile, Some(WeaponStroke::Aim(2.0)))[hammer],
            0.0
        );
        assert_eq!(
            components(profile, Some(WeaponStroke::Release(0.5)))[hammer],
            1.0
        );
        assert_eq!(
            components(profile, Some(WeaponStroke::Reload(0.0)))[hammer],
            1.0
        );
        assert_eq!(
            components(profile, Some(WeaponStroke::Reload(1.0)))[hammer],
            0.0
        );
        // The kick starts from the aim, peaks within a few frames of the shot and is gone by the
        // end of the cooldown.
        let (shot, _) = weapon_motion(profile, WeaponStroke::Release(0.0));
        let (peak, _) = weapon_motion(profile, WeaponStroke::Release(KICK_ATTACK));
        let (rest, _) = weapon_motion(profile, WeaponStroke::Release(1.0));
        assert!(shot.length() < 1e-6 && peak.z < -0.05 && rest.length() < 1e-6);
        let after = weapon_motion(profile, WeaponStroke::Release(KICK_ATTACK + 1e-4)).0;
        assert!(
            peak.distance(after) < 1e-3,
            "the kick is continuous at its peak"
        );
    }

    #[test]
    fn the_bow_draws_while_aiming_and_the_string_snaps_forward_on_release() {
        let profile = WEAPONS.get("arco-explorador");
        let string = ARTICULATED_JOINTS
            .iter()
            .position(|j| *j == "bow_string")
            .unwrap();
        assert_eq!(
            components(profile, Some(WeaponStroke::Aim(0.0)))[string],
            0.0
        );
        assert_eq!(
            components(profile, Some(WeaponStroke::Aim(5.0)))[string],
            1.0
        );
        assert_eq!(
            components(profile, Some(WeaponStroke::Release(0.0)))[string],
            1.0
        );
        assert_eq!(
            components(profile, Some(WeaponStroke::Release(0.05)))[string],
            0.0
        );
        assert_eq!(components(profile, None)[string], 0.0);
    }
}
