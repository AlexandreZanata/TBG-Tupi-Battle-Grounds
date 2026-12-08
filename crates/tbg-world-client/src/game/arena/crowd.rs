//! The Ancestral Arena's client-only crowd (`ADR-0070` §17): spectators, gate guardians and
//! mount handlers spawned as dressed parametric humans while the explorer is in an arena
//! region. They idle, turn to the sand and cheer when a bout starts or ends. Never
//! authoritative, never collidable; the spectator count follows the graphics profile.

use bevy::prelude::*;
use tbg_world_core::RegionId;

use super::figures::{self, Figure, Role};
use crate::assets::{AnimationBinding, AssetId, play_animation, request_lod, spawn_asset};
use crate::game::{
    ClientStatus, GameCatalog, GameFrame,
    living::Living,
    settings::{SettingsState, quality::Detail},
    world_dressing::Dressing,
};

/// Figures farther than this from the explorer are not spawned.
const SPAWN_M: f32 = 95.0;
/// Guardians and handlers draw the full body within this distance; spectators never do.
const NEAR_M: f32 = 23.0;
/// Seconds over which spectators take up a cheer, so it ripples around the stands.
const CHEER_SPREAD_S: f32 = 1.2;

#[derive(Component)]
pub(super) struct CrowdMember {
    index: usize,
    /// The level of detail last requested for guardians and handlers.
    coarse: bool,
}

#[derive(Default)]
pub(super) struct Crowd {
    region: Option<RegionId>,
    detail: Option<Detail>,
    figures: Vec<Figure>,
    actors: Vec<Option<Entity>>,
    /// Live bouts last seen, to cheer when one starts or ends.
    live: Vec<u32>,
    cheer_at: Option<f32>,
}

/// Spectators per graphics profile (guardians and handlers always stand).
const fn spectators(detail: Detail) -> usize {
    match detail {
        Detail::Low => 6,
        Detail::Medium => 12,
        Detail::High => 18,
        Detail::Ultra => 24,
    }
}

impl Crowd {
    fn clear(&mut self, commands: &mut Commands) {
        for e in self.actors.drain(..).flatten() {
            commands.entity(e).despawn();
        }
        self.figures.clear();
    }
}

fn spawn(commands: &mut Commands, figure: &Figure, index: usize, ground: f32) -> Option<Entity> {
    let model = AssetId::parse(crate::appearance::BODY_ASSET)?;
    let (recipe, attire) = figures::look(crate::appearance::catalog::catalog(), figure);
    let actor = spawn_asset(
        commands,
        model,
        Transform::from_xyz(figure.at.x, ground + figure.lift, figure.at.y)
            .with_rotation(Quat::from_rotation_y(figure.yaw)),
    );
    commands.entity(actor).insert((
        Name::new(match figure.role {
            Role::Spectator => "Arena spectator",
            Role::Guardian => "Arena guardian",
            Role::Handler => "Arena mount handler",
        }),
        CrowdMember {
            index,
            coarse: true,
        },
        crate::appearance::AppearanceLook(recipe),
        attire,
    ));
    request_lod(commands, actor, 1);
    play_animation(commands, actor, "idle");
    Some(actor)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    ground: Res<Dressing>,
    settings: Res<SettingsState>,
    mut crowd: Local<Crowd>,
    mut members: Query<(
        &mut CrowdMember,
        &mut Transform,
        Option<&mut Living>,
        Option<&AnimationBinding>,
    )>,
) {
    let key = frame
        .region_id
        .filter(|_| frame.status == ClientStatus::Active);
    if key != crowd.region || Some(settings.detail) != crowd.detail {
        crowd.clear(&mut commands);
        crowd.region = key;
        crowd.detail = Some(settings.detail);
        if let Some(region) = key.and_then(|id| catalog.0.region_by_id(id)) {
            crowd.figures = figures::figures(region, spectators(settings.detail));
            crowd.actors = vec![None; crowd.figures.len()];
        }
    }
    if crowd.figures.is_empty() {
        return;
    }
    let Some(player) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let player = Vec2::new(player.x_cm, player.z_cm) * 0.01;
    let now = time.elapsed_secs();
    // F6: compare in place; the buffer is rewritten only when a bout starts or ends.
    let live = || {
        frame
            .arena
            .iter()
            .flat_map(|view| view.bouts.iter().filter(|b| b.live).map(|b| b.bout))
    };
    if !live().eq(crowd.live.iter().copied()) {
        crowd.live.clear();
        crowd.live.extend(live());
        crowd.cheer_at = Some(now);
    }
    let cheer = crowd.cheer_at;
    for index in 0..crowd.figures.len() {
        let figure = crowd.figures[index];
        let distance = player.distance(figure.at);
        match crowd.actors[index] {
            None if distance <= SPAWN_M => {
                let height = ground.height_at(figure.at).unwrap_or(0.0);
                crowd.actors[index] = spawn(&mut commands, &figure, index, height);
            }
            Some(e) if distance > SPAWN_M + 8.0 => {
                commands.entity(e).despawn();
                crowd.actors[index] = None;
            }
            Some(e) => {
                let Ok((mut member, mut tr, body, binding)) = members.get_mut(e) else {
                    continue;
                };
                // F3: write the transform only when the ground under the figure moved.
                let y = ground.height_at(figure.at).unwrap_or(0.0) + figure.lift;
                if (tr.translation.y - y).abs() > 1e-3 {
                    tr.translation.y = y;
                }
                let coarse = figure.role == Role::Spectator || distance > NEAR_M;
                if coarse != member.coarse {
                    request_lod(&mut commands, e, usize::from(coarse));
                    member.coarse = coarse;
                }
                let Some(mut body) = body else {
                    continue;
                };
                let delay = (member.index as f32 * 0.37).rem_euclid(CHEER_SPREAD_S);
                if figure.role == Role::Spectator
                    && cheer
                        .is_some_and(|t| now >= t + delay && now - time.delta_secs() < t + delay)
                {
                    body.greet();
                }
                body.at_counter(
                    u64::from(figure.seed),
                    figure.yaw,
                    distance,
                    time.delta_secs(),
                    binding,
                );
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0070_lower_profiles_seat_fewer_spectators() {
        let counts = [Detail::Low, Detail::Medium, Detail::High, Detail::Ultra].map(spectators);
        assert!(counts.windows(2).all(|w| w[0] < w[1]), "{counts:?}");
        assert!(
            counts[3] <= 24,
            "the crowd stays inside the 25-figure crowd budget"
        );
    }
}
