//! Native framebuffer tour of the arsenal, regional atlas and live hunting grounds.

use super::{
    CameraOverride, GameCatalog, GameFrame, LanguagePreference, Order, Orders, OutpostTour,
    Session, Stage, TourUi, save,
};
use bevy::prelude::*;
use tbg_world_core::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    Equip(u8),
    Fire(u8),
    PhotographShot(u8),
    Reload(u8),
    PlazaMap,
    Gate,
    ForestMap,
    Habitat(usize),
    RoostRadar,
}

const WEAPONS: [&str; 7] = [
    "10-besta-release.png",
    "11-bacamarte-flash.png",
    "12-carabina-flash.png",
    "20-pistola-dupla-flash.png",
    "21-arco-ipe-release.png",
    "22-mosquete-alfa-flash.png",
    "23-arco-explorador-release.png",
];
// Each view places the residents in the foreground and their landmark on the same sightline.
// The offset is relative to the authoritative home; the focal landmark is in region meters.
const HABITATS: [(&str, &str, Vec3, Vec3); 4] = [
    (
        "capybara-meadow",
        "15-capybara-lagoon.png",
        Vec3::new(5.0, 4.2, 10.5),
        Vec3::new(12.0, 0.65, -36.0),
    ),
    (
        "toxodon-wallow",
        "16-toxodon-wallow.png",
        Vec3::new(-5.0, 4.8, -11.5),
        Vec3::new(56.0, 0.8, 52.0),
    ),
    (
        "creature-home",
        "17-predator-den.png",
        Vec3::new(-4.8, 4.4, 10.6),
        Vec3::new(23.85, 0.85, -9.35),
    ),
    (
        "terror-bird-roost",
        "18-terror-bird-roost.png",
        Vec3::new(-5.6, 3.9, 8.5),
        Vec3::new(71.85, 1.0, -47.85),
    ),
];

fn weapon_camera(frame: &GameFrame, pos: Vec3, yaw: f32) -> Transform {
    let forward = frame
        .target
        .and_then(|(id, gen_id)| {
            frame
                .entities
                .iter()
                .find(|e| e.id == id && e.generation == gen_id)
        })
        .map(|e| Vec3::new(e.draw_x_cm * 0.01 - pos.x, 0.0, e.draw_z_cm * 0.01 - pos.z))
        .and_then(Vec3::try_normalize)
        .unwrap_or_else(|| Quat::from_rotation_y(yaw) * Vec3::Z);
    let side = Vec3::Y.cross(forward);
    let focus = pos + forward * 0.28 + Vec3::Y * 1.54;
    Transform::from_translation(focus - side * 2.85 + forward * 1.30 + Vec3::Y * 0.78)
        .looking_at(focus, Vec3::Y)
}

fn next_weapon(id: u8) -> Stop {
    if id == 2 || id == 5 {
        Stop::PlazaMap
    } else {
        Stop::Equip(id + 1)
    }
}

fn ensure_walk(orders: &mut Orders, destination: Position) {
    if orders.order != Order::MoveTo(destination) {
        orders.give(Order::MoveTo(destination));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn step(
    stop: Stop,
    commands: &mut Commands,
    now: f32,
    frame: &GameFrame,
    catalog: &GameCatalog,
    session: &mut Session,
    orders: &mut Orders,
    camera: &mut CameraOverride,
    ui: &mut TourUi,
    tour: &mut OutpostTour,
    pos: Vec3,
    settled: bool,
) {
    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let elapsed = now - tour.stage_since;
    let next = match stop {
        Stop::Equip(id) => {
            ui.settings.open = false;
            if ui.settings.language != LanguagePreference::PtBr {
                ui.settings.language = LanguagePreference::PtBr;
                ui.settings.locale_changed_seq = ui.settings.locale_changed_seq.wrapping_add(1);
            }
            if ui.autofarm.active_species.is_none() {
                ui.autofarm.toggle("capybara-juvenile", pos);
            }
            camera.0 = Some(weapon_camera(frame, pos, local.facing_radians));
            if local.weapon_id != id {
                if ui.bag.requested_weapon.is_none() && elapsed > tour.retry_at {
                    ui.bag.requested_weapon = Some(id);
                    tour.retry_at = elapsed + 1.0;
                }
            } else if settled && elapsed >= 0.65 {
                tour.shot_seq = local.action_seq;
                tour.enter(Stage::Frontier(Stop::Fire(id)), now);
                return;
            }
            if elapsed < 15.0 {
                return;
            }
            tour.missing.push(WEAPONS[usize::from(id)]);
            next_weapon(id)
        }
        Stop::Fire(id) => {
            camera.0 = Some(weapon_camera(frame, pos, local.facing_radians));
            let launched = local.action_seq != tour.shot_seq
                && matches!(
                    local.action,
                    crate::game::sync::ACTION_SHOOT | crate::game::sync::ACTION_DUAL_ATTACK
                );
            tour.shot_seq = local.action_seq;
            if local.weapon_id == id && launched {
                Stop::PhotographShot(id)
            } else {
                if elapsed < 35.0 {
                    return;
                }
                tour.missing.push(WEAPONS[usize::from(id)]);
                next_weapon(id)
            }
        }
        Stop::PhotographShot(id) => {
            camera.0 = Some(weapon_camera(frame, pos, local.facing_radians));
            save(commands, &tour.dir, WEAPONS[usize::from(id)]);
            tour.screenshot_wait = 7;
            if id >= 3 {
                Stop::Reload(id)
            } else {
                next_weapon(id)
            }
        }
        Stop::Reload(id) => {
            camera.0 = Some(weapon_camera(frame, pos, local.facing_radians));
            let name = match id {
                3 => "23-pistola-reload.png",
                4 => "24-arco-nock.png",
                _ => "25-mosquete-reload.png",
            };
            if local.action == crate::game::sync::ACTION_RELOAD {
                save(commands, &tour.dir, name);
                tour.screenshot_wait = 6;
            } else if elapsed < 8.0 {
                return;
            } else {
                tour.missing.push(name);
            }
            if id == 5 {
                tour.enter(Stage::Finish, now);
                return;
            }
            Stop::Equip(id + 1)
        }
        Stop::PlazaMap => {
            ui.autofarm.cancel();
            orders.cancel();
            session.sync.clear_target();
            camera.0 = None;
            ui.map.open = true;
            if elapsed < 0.9 {
                return;
            }
            save(commands, &tour.dir, "13-outpost-field-map.png");
            tour.screenshot_wait = 6;
            Stop::Gate
        }
        Stop::Gate => {
            ui.map.open = false;
            if frame
                .region_id
                .is_some_and(|id| catalog.0.region_id("outer-forest") == Some(id))
            {
                orders.cancel();
                Stop::ForestMap
            } else {
                ensure_walk(orders, Position::new(3200, 0));
                if elapsed < 75.0 {
                    return;
                }
                tour.missing.push("forest passage and captures 14-19");
                tour.enter(Stage::Finish, now);
                return;
            }
        }
        Stop::ForestMap => {
            ui.map.open = true;
            if !settled || elapsed < 1.5 {
                return;
            }
            save(commands, &tour.dir, "14-outer-forest-field-map.png");
            tour.screenshot_wait = 6;
            Stop::Habitat(0)
        }
        Stop::Habitat(idx) => {
            ui.map.open = false;
            let (pad, name, offset, landmark) = HABITATS[idx];
            let Some(home) = catalog
                .0
                .region("outer-forest")
                .and_then(|r| r.spawn_pad_position(pad))
            else {
                tour.missing.push(name);
                tour.enter(Stage::Finish, now);
                return;
            };
            let center = Vec3::new(home.x_cm as f32 * 0.01, 0.4, home.z_cm as f32 * 0.01);
            // Walk within the normal interest radius so that the species is present in its habitat.
            let view_at = Position::new(home.x_cm - 480, home.z_cm + 430);
            if pos.distance(center) > 13.0 {
                ensure_walk(orders, view_at);
                if elapsed < 65.0 {
                    return;
                }
                tour.missing.push(name);
            } else {
                orders.cancel();
                let focus = (center + Vec3::Y * 1.2).lerp(landmark, 0.40);
                camera.0 =
                    Some(Transform::from_translation(center + offset).looking_at(focus, Vec3::Y));
                if tour.focus_since.is_none() {
                    tour.focus_since = Some(now);
                }
                if now - tour.focus_since.unwrap_or(now) < 1.5 || !settled && elapsed < 65.0 {
                    return;
                }
                save(commands, &tour.dir, name);
                tour.screenshot_wait = 6;
            }
            if idx + 1 == HABITATS.len() {
                Stop::RoostRadar
            } else {
                Stop::Habitat(idx + 1)
            }
        }
        Stop::RoostRadar => {
            camera.0 = None;
            if ui.autofarm.nearby.iter().any(|n| n.key == "terror-bird") {
                if ui.autofarm.active_species.is_none() {
                    ui.autofarm.toggle("terror-bird", pos);
                    tour.focus_since = Some(now);
                } else if tour.focus_since.is_some_and(|t| now - t > 0.5) {
                    save(commands, &tour.dir, "19-terror-bird-autofarm.png");
                    tour.screenshot_wait = 9;
                    tour.enter(Stage::Finish, now);
                }
                return;
            }
            if elapsed < 12.0 {
                return;
            }
            tour.missing.push("19-terror-bird-autofarm.png");
            tour.enter(Stage::Finish, now);
            return;
        }
    };
    tour.enter(Stage::Frontier(next), now);
}
