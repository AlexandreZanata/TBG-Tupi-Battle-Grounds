//! Micro-habitat spot ambience (ENV15): now and then a positioned one-shot from the nearest
//! themed habitat.

use bevy::prelude::*;

use super::{AmbientCall, AmbientCalls, MAX_QUEUED_CALLS, Population, species};
use crate::game::world_dressing::Dressing;

/// Spot ambience: now and then, a one-shot from a nearby micro-habitat (frogs in the marsh,
/// drips in the fern grove, creaking conifers, pebbles on the fossil slopes).
pub(super) fn spot_ambience(
    population: &mut Population,
    dressing: &Dressing,
    calls: &mut AmbientCalls,
    player: Vec3,
    now: f32,
) {
    if now < population.next_spot {
        return;
    }
    population.next_spot = now + population.dice.range(7.0, 15.0);
    let nearest = dressing
        .micro()
        .iter()
        .filter_map(|micro| species::spot(micro.theme).map(|spot| (micro, spot)))
        .map(|(micro, spot)| {
            (
                micro.center.distance(player.xz()) - micro.radius,
                micro,
                spot,
            )
        })
        .filter(|(distance, ..)| *distance < 28.0)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, micro, (key, events))) = nearest else {
        return;
    };
    let dice = &mut population.dice;
    let at = micro.center
        + Vec2::from_angle(dice.unit() * std::f32::consts::TAU)
            * dice.unit().sqrt()
            * micro.radius
            * 0.7;
    let event = events[(dice.unit() * events.len() as f32) as usize % events.len()];
    if calls.0.len() < MAX_QUEUED_CALLS {
        calls.0.push(AmbientCall {
            key,
            events: [event, events[0], ""],
            count: 2,
            at,
            gain: 0.7,
        });
    }
}
