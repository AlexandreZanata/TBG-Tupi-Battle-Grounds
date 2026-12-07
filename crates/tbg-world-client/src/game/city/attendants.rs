//! Place actual humanoid rigs at the shared counters and let nearby attendants turn to their visitor.
use super::{ServiceContext, Target};
use crate::assets::{
    AnimationBinding, AssetId, attach_equipment, play_animation, request_lod, spawn_asset,
};
use crate::game::{ClientStatus, GameCatalog, GameFrame, living::Living, world_dressing::Dressing};
use bevy::prelude::*;
use std::collections::BTreeMap;
use tbg_world_core::RegionId;

#[derive(Component)]
pub(in crate::game) struct Attendant {
    index: usize,
    base_yaw: f32,
    coarse: bool,
    /// ADR-0067 §3: bows when a visitor opens the counter.
    greets: bool,
    serving: bool,
}
#[derive(Default)]
pub(in crate::game) struct Residents {
    region: Option<RegionId>,
    actors: BTreeMap<usize, Entity>,
}

fn gear(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "explorer_lodge" | "expedition_center" | "ancestral_museum" => {
            Some(("back", "bag_explorer_pack"))
        }
        "resource_market"
        | "player_market"
        | "mount_artisan"
        | "frontier_apothecary"
        | "grand_ranch" => Some(("hip", "bag_hunter_satchel")),
        id if TENDED.contains(&id) => Some(("hip", "bag_hunter_satchel")),
        "training_ground" => Some(("back", "arco_longo_ipe")),
        _ => None,
    }
}
/// The productive establishments (ADR-0050), whose attendants tend their yard between visitors.
const TENDED: [&str; 5] = [
    "forest_sawmill",
    "basalt_quarry",
    "highland_mine",
    "frontier_tannery",
    "fiber_workshop",
];
/// Seconds an establishment attendant spends at the counter, then at the work behind it.
const AT_COUNTER_S: f32 = 10.0;
const TENDING_S: f32 = 6.0;

/// Where an idle attendant faces: establishment attendants turn from the counter to their
/// yard and back on a slow, staggered cycle. Purely presentational.
fn idle_yaw(service: &str, base_yaw: f32, index: usize, now: f32) -> f32 {
    if !TENDED.contains(&service) {
        return base_yaw;
    }
    let phase = (now + index as f32 * 3.7).rem_euclid(AT_COUNTER_S + TENDING_S);
    if phase < AT_COUNTER_S {
        base_yaw
    } else {
        base_yaw + 2.6
    }
}

pub(in crate::game) fn update(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    ground: Res<Dressing>,
    ctx: Res<ServiceContext>,
    mut residents: Local<Residents>,
    mut actors: Query<(
        &mut Attendant,
        &mut Transform,
        Option<&mut Living>,
        Option<&AnimationBinding>,
    )>,
) {
    let key = frame
        .region_id
        .filter(|_| frame.status == ClientStatus::Active);
    if key != residents.region {
        for (_, e) in std::mem::take(&mut residents.actors) {
            commands.entity(e).despawn();
        }
        residents.region = key;
    }
    let Some(region) = key.and_then(|id| catalog.0.region_by_id(id)) else {
        return;
    };
    let Some(player) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let player = Vec2::new(player.x_cm, player.z_cm) * 0.01;
    for (index, service) in region.settlement_services().iter().enumerate() {
        let npc = &service.npc;
        let pos = Vec2::new(npc.x_cm as f32, npc.z_cm as f32) * 0.01;
        let distance = player.distance(pos);
        if distance > 47. {
            if let Some(e) = residents.actors.remove(&index) {
                commands.entity(e).despawn();
            }
            continue;
        }
        if let Some(&e) = residents.actors.get(&index) {
            if let Ok((mut npc, mut tr, body, binding)) = actors.get_mut(e) {
                let coarse = if npc.coarse {
                    distance > 19.
                } else {
                    distance > 23.
                };
                if coarse != npc.coarse {
                    request_lod(&mut commands, e, usize::from(coarse));
                    npc.coarse = coarse;
                }
                let serving = ctx.open && ctx.near == Some(Target::Building(npc.index));
                let greet = serving && !npc.serving && npc.greets;
                npc.serving = serving;
                let target = if serving {
                    (player.x - pos.x).atan2(player.y - pos.y)
                } else {
                    idle_yaw(&service.id, npc.base_yaw, index, time.elapsed_secs())
                };
                tr.rotation = tr.rotation.slerp(
                    Quat::from_rotation_y(target),
                    1. - (-time.delta_secs() * 4.).exp(),
                );
                tr.translation.y = ground.height_at(pos).unwrap_or(0.);
                if let Some(mut body) = body {
                    if greet {
                        body.greet();
                    }
                    body.at_counter(
                        index as u64 + 1,
                        target,
                        distance,
                        time.delta_secs(),
                        binding,
                    );
                }
            }
            continue;
        }
        if distance > 42. {
            continue;
        }
        // ADR-0067 §3: a quest NPC with a Character Creator look wears it instead of its roster model.
        let look = crate::game::chronicles::npc_looks::look(&npc.id);
        let model_id = if look.is_some() {
            crate::appearance::BODY_ASSET
        } else {
            npc.model.as_str()
        };
        let Some(model) = AssetId::parse(model_id) else {
            continue;
        };
        let base_yaw = f32::from(npc.yaw_deg).to_radians();
        let actor = spawn_asset(
            &mut commands,
            model,
            Transform::from_xyz(pos.x, ground.height_at(pos).unwrap_or(0.), pos.y)
                .with_rotation(Quat::from_rotation_y(base_yaw)),
        );
        commands.entity(actor).insert((
            Name::new(npc.name.clone()),
            Attendant {
                index,
                base_yaw,
                coarse: distance > 23.,
                greets: look.is_some_and(|l| l.greets),
                serving: false,
            },
        ));
        if let Some(look) = look {
            commands
                .entity(actor)
                .insert((crate::appearance::AppearanceLook(look.recipe), look.attire));
        }
        if distance > 23. {
            request_lod(&mut commands, actor, 1);
        }
        let clip = if look.is_some() {
            "idle"
        } else {
            npc.animation.as_str()
        };
        play_animation(&mut commands, actor, clip);
        if look.is_none()
            && let Some((socket, id)) = gear(&service.id)
            && let Some(id) = AssetId::parse(id)
        {
            attach_equipment(&mut commands, actor, socket, id);
        }
        residents.actors.insert(index, actor);
    }
}
