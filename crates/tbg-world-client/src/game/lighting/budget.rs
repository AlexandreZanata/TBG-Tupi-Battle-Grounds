//! Allocate and crossfade a fixed point-light pool within each graphics tier's limits.

use bevy::prelude::*;

use super::{Conditions, Emitter};
use crate::game::{
    GameFrame,
    scene::WorldCamera,
    settings::{
        SettingsState,
        graphics::{Detail, POINT_LIGHT_POOL_SIZE},
    },
};

const MAX_LIGHTS: usize = POINT_LIGHT_POOL_SIZE;
const SELECT_INTERVAL: f32 = 0.12;
const FADE_S: f32 = 0.32;
const RETAIN_BONUS: f32 = 0.12;

#[derive(Clone, Copy)]
struct Limit {
    lights: usize,
    shadows: usize,
}

impl Limit {
    fn for_detail(detail: Detail) -> Self {
        let configuration = detail.configuration();
        Self {
            lights: configuration.point_lights,
            shadows: configuration.point_light_shadows,
        }
    }
}

#[derive(Component)]
pub(super) struct LightSlot {
    index: usize,
    source: Option<Entity>,
    gain: f32,
}

impl LightSlot {
    fn clear(&mut self) {
        self.source = None;
        self.gain = 0.0;
    }

    fn retarget(
        &mut self,
        targets: &[Option<Entity>],
        assigned: &mut [Option<Entity>; MAX_LIGHTS],
        fade_step: f32,
    ) {
        if assigned[self.index].is_none() {
            self.clear();
        }
        let selected = self.source.is_some() && targets.contains(&self.source);
        self.gain = (self.gain + if selected { fade_step } else { -fade_step }).clamp(0.0, 1.0);
        if self.gain == 0.0 {
            self.source = targets
                .iter()
                .flatten()
                .copied()
                .find(|id| !assigned.contains(&Some(*id)));
            assigned[self.index] = self.source;
        }
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    source: Entity,
    score: f32,
}

#[derive(Default)]
pub(super) struct Selection {
    candidates: Vec<Candidate>,
    targets: [Option<Entity>; MAX_LIGHTS],
    detail: Option<Detail>,
    until_next: f32,
}

impl Selection {
    fn refresh(
        &mut self,
        detail: Detail,
        dt: f32,
        assigned: &[Option<Entity>; MAX_LIGHTS],
        candidates: impl Iterator<Item = Candidate>,
    ) {
        self.until_next -= dt;
        if self.until_next > 0.0 && self.detail == Some(detail) {
            return;
        }
        self.detail = Some(detail);
        self.until_next = SELECT_INTERVAL;
        self.candidates.clear();
        self.candidates.extend(candidates);
        self.targets = rank(
            &mut self.candidates,
            assigned,
            Limit::for_detail(detail).lights,
        );
    }
}

pub(super) fn setup(mut commands: Commands) {
    for index in 0..MAX_LIGHTS {
        commands.spawn((
            Name::new("Night light pool slot"),
            LightSlot {
                index,
                source: None,
                gain: 0.0,
            },
            PointLight {
                intensity: 0.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

pub(super) fn update(
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    time: Res<Time>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    emitters: Query<(Entity, &Emitter)>,
    mut selection: Local<Selection>,
    mut slots: Query<(
        &mut LightSlot,
        &mut PointLight,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let conditions = Conditions::at(&frame);
    let limit = Limit::for_detail(settings.detail);
    let local = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .map(|entity| Vec2::new(entity.draw_x_cm, entity.draw_z_cm) * 0.01);
    let viewpoint = camera.single().ok();
    let mut assigned = [None; MAX_LIGHTS];
    for (slot, _, _, _) in &slots {
        if slot.index < limit.lights
            && let Some(source) = slot.source
            && emitters.get(source).is_ok()
        {
            assigned[slot.index] = Some(source);
        }
    }

    selection.refresh(
        settings.detail,
        time.delta_secs(),
        &assigned,
        emitters.iter().filter_map(|(source, emitter)| {
            relevance(emitter, local?, viewpoint, conditions)
                .map(|score| Candidate { source, score })
        }),
    );

    let fade_step = time.delta_secs() / FADE_S;
    let active_targets = &selection.targets[..limit.lights];
    for (mut slot, mut light, mut transform, mut visibility) in &mut slots {
        if slot.index >= limit.lights || local.is_none() || conditions.hour.is_none() {
            slot.clear();
            hide(&mut light, &mut visibility);
            continue;
        }
        slot.retarget(active_targets, &mut assigned, fade_step);
        let Some((_, emitter)) = slot.source.and_then(|source| emitters.get(source).ok()) else {
            hide(&mut light, &mut visibility);
            continue;
        };
        let (color, lumens, _, radius) = emitter.kind.profile();
        let position = emitter.origin + Vec3::Y * (radius * emitter.scale);
        let flicker = (time.elapsed_secs_wrapped() * 7.3 + emitter.group as f32).sin() * 0.04
            + (time.elapsed_secs_wrapped() * 10.7 + emitter.group as f32 * 2.1).sin() * 0.026;
        let fade = slot.gain * slot.gain * (3.0 - 2.0 * slot.gain);
        let output =
            lumens * conditions.strength(emitter.kind, emitter.group) * fade * (1.0 + flicker);
        if output <= 1.0 {
            hide(&mut light, &mut visibility);
            continue;
        }
        light.color = color;
        light.intensity = output;
        light.range = emitter.kind.range_in_fog(conditions.fog);
        light.radius = radius;
        light.shadow_maps_enabled =
            selection.targets[..limit.shadows].contains(&slot.source) && output > 32.0;
        if transform.translation != position {
            transform.translation = position;
        }
        visibility.set_if_neq(Visibility::Inherited);
    }
}

fn hide(light: &mut Mut<PointLight>, visibility: &mut Mut<Visibility>) {
    if light.intensity != 0.0 {
        light.intensity = 0.0;
    }
    if light.shadow_maps_enabled {
        light.shadow_maps_enabled = false;
    }
    if **visibility != Visibility::Hidden {
        **visibility = Visibility::Hidden;
    }
}

fn relevance(
    emitter: &Emitter,
    local: Vec2,
    camera: Option<&GlobalTransform>,
    conditions: Conditions,
) -> Option<f32> {
    let range = emitter.kind.range_in_fog(conditions.fog);
    let distance_squared = local.distance_squared(emitter.origin.xz());
    let strength = conditions.strength(emitter.kind, emitter.group);
    if distance_squared > (range * 1.40).powi(2) || strength <= 0.004 {
        return None;
    }
    let nearby = 1.0 / (1.0 + distance_squared / range.powi(2));
    let visible = camera.map_or(0.0, |camera| {
        let direction = (emitter.origin - camera.translation()).normalize_or_zero();
        direction.dot(camera.rotation() * Vec3::NEG_Z).max(0.0)
    });
    Some(nearby * strength + visible * 0.13 + emitter.priority)
}

fn rank(
    candidates: &mut [Candidate],
    previous: &[Option<Entity>; MAX_LIGHTS],
    limit: usize,
) -> [Option<Entity>; MAX_LIGHTS] {
    let score = |candidate: &Candidate| {
        candidate.score
            + if previous.contains(&Some(candidate.source)) {
                RETAIN_BONUS
            } else {
                0.0
            }
    };
    candidates.sort_unstable_by(|a, b| {
        score(b)
            .total_cmp(&score(a))
            .then_with(|| a.source.to_bits().cmp(&b.source.to_bits()))
    });
    let mut result = [None; MAX_LIGHTS];
    for (slot, candidate) in result.iter_mut().zip(candidates.iter().take(limit)) {
        *slot = Some(candidate.source);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c022_artificial_lights_and_shadow_limits_bound_the_pool() {
        for (detail, lights, shadows) in [
            (Detail::Low, 4, 0),
            (Detail::Medium, 8, 0),
            (Detail::High, 12, 1),
            (Detail::ExtraHigh, 24, 2),
        ] {
            let caps = Limit::for_detail(detail);
            let mut world = World::new();
            let mut candidates: Vec<_> = (0..(MAX_LIGHTS * 2))
                .map(|_| Candidate {
                    source: world.spawn_empty().id(),
                    score: 1.0,
                })
                .collect();
            let rank = rank(&mut candidates, &[None; MAX_LIGHTS], caps.lights);
            assert_eq!(rank.iter().flatten().count(), lights);
            assert_eq!(caps.shadows, shadows);
        }
    }

    #[test]
    fn c022_resident_source_hysteresis_avoids_a_small_distance_swap() {
        let mut world = World::new();
        let resident = world.spawn_empty().id();
        let newcomer = world.spawn_empty().id();
        let mut candidates = [
            Candidate {
                source: resident,
                score: 0.5,
            },
            Candidate {
                source: newcomer,
                score: 0.56,
            },
        ];
        let mut previous = [None; MAX_LIGHTS];
        previous[0] = Some(resident);
        assert_eq!(rank(&mut candidates, &previous, 1)[0], Some(resident));
        candidates
            .iter_mut()
            .find(|candidate| candidate.source == newcomer)
            .unwrap()
            .score = 0.8;
        assert_eq!(rank(&mut candidates, &previous, 1)[0], Some(newcomer));
    }
}
