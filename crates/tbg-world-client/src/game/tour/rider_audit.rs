//! Native framebuffer audit of the three rider bodies, saddle families, weapons and transitions.

use std::{fs::OpenOptions, io::Write};

use super::*;
use crate::game::{
    roster,
    sync::{ACTION_DISMOUNTING, ACTION_MOUNTING},
};
use tbg_world_core::content::DefinitionKind;

const FAMILY: [&str; 3] = ["starter-mount", "carnotaurus-forest", "ankylosaurus-moss"];
const STABLE: Position = Position::new(1550, -1180);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Step {
    Walk,
    SetMount,
    Prepare,
    Inspect,
    Descend,
    Ascend,
    Restart,
    Reverse,
    Stop,
}

#[derive(Default)]
pub(super) struct Audit {
    family: usize,
    skin: usize,
    weapon: u8,
    first_weapon: u8,
    foot: bool,
    prior: Option<String>,
    transitions: [bool; 2],
}

#[allow(clippy::too_many_arguments)]
pub(super) fn step(
    step: Step,
    now: f32,
    frame: &GameFrame,
    local: &super::super::RenderEntity,
    catalog: &GameCatalog,
    session: &mut Session,
    orders: &mut Orders,
    camera: &mut CameraOverride,
    ui: &mut TourUi,
    tour: &mut OutpostTour,
    commands: &mut Commands,
) {
    let t = now - tour.stage_since;
    let pos = Vec3::new(local.draw_x_cm * 0.01, 0.0, local.draw_z_cm * 0.01);
    let look = pos + Vec3::Y * 1.1;
    let side = Quat::from_rotation_y(local.facing_radians) * Vec3::new(4.1, 1.15, 2.8);
    let aimed = local
        .rider
        .aim
        .and_then(|key| frame.entities.iter().find(|e| (e.id, e.generation) == key));
    let orbit = if matches!(step, Step::Prepare | Step::Inspect)
        && let Some(prey) = aimed
        && let Some(forward) = Vec3::new(
            prey.draw_x_cm - local.draw_x_cm,
            0.,
            prey.draw_z_cm - local.draw_z_cm,
        )
        .try_normalize()
    {
        // The grip side stays visible when the rider aims behind the mount.
        Vec3::Y.cross(forward) * 3.95 + forward * 2.35 + Vec3::Y * 1.2
    } else {
        side
    };
    camera.0 = Some(Transform::from_translation(look + orbit).looking_at(look, Vec3::Y));
    if t > 32.0 {
        capture("timeout", frame, local, ui, tour, commands);
        tour.missing.push("rider-audit-timeout");
        tour.enter(Stage::Finish, now);
        return;
    }
    let enter = |tour: &mut OutpostTour, s| tour.enter(Stage::Rider(s), now);
    match step {
        Step::Walk => {
            if ui.stable.in_zone {
                orders.cancel();
                enter(tour, Step::SetMount);
            } else if orders.order == Order::Idle {
                orders.give(Order::MoveTo(STABLE));
            }
        }
        Step::SetMount => {
            let wanted = FAMILY[tour.rider.family];
            let equipped = catalog
                .0
                .definition_id(local.content_ref)
                .is_some_and(|d| d.key == wanted);
            if !equipped && t >= tour.retry_at {
                ui.stable.requested_mount = Some(wanted);
                tour.retry_at = t + 0.5;
            }
            if equipped && t > 0.40 {
                enter(tour, Step::Prepare);
            }
        }
        Step::Prepare => {
            let appearance = &roster::entries()[tour.rider.skin].id;
            tour.rider
                .prior
                .get_or_insert_with(|| ui.settings.appearance.clone());
            ui.settings.appearance.clone_from(appearance);
            ui.bag.requested_weapon = Some(tour.rider.weapon);
            if let Some(prey) = frame
                .entities
                .iter()
                .filter(|e| {
                    e.life == EntityLife::Live
                        && catalog
                            .0
                            .definition_id(e.content_ref)
                            .is_some_and(|d| d.kind == DefinitionKind::Creature)
                })
                .min_by(|a, b| {
                    let distance = |row: &super::super::RenderEntity| {
                        (row.x_cm - local.x_cm).hypot(row.z_cm - local.z_cm)
                    };
                    distance(a).total_cmp(&distance(b))
                })
            {
                session.sync.select_pointer_target(
                    &catalog.0,
                    Some((prey.id, prey.generation)),
                    session.clock.elapsed(),
                );
            }
            enter(tour, Step::Inspect);
        }
        Step::Inspect => {
            if t < 0.75 || local.weapon_id != tour.rider.weapon {
                return;
            }
            capture(
                if tour.rider.foot { "on-foot" } else { "seated" },
                frame,
                local,
                ui,
                tour,
                commands,
            );
            if tour.rider.weapon < tour.rider.first_weapon + 2 {
                tour.rider.weapon += 1;
                enter(tour, Step::Prepare);
            } else {
                tour.rider.weapon = tour.rider.first_weapon;
                tour.rider.transitions = [false; 2];
                ui.mounting.requested = true;
                enter(
                    tour,
                    if tour.rider.foot {
                        Step::Ascend
                    } else {
                        Step::Descend
                    },
                );
            }
        }
        Step::Descend | Step::Ascend => {
            let mounting = step == Step::Ascend;
            let expected = if mounting {
                ACTION_MOUNTING
            } else {
                ACTION_DISMOUNTING
            };
            let rule = catalog.0.mount().rider();
            let ticks = if mounting {
                rule.mount_ticks()
            } else {
                rule.dismount_ticks()
            };
            let p = 1.0 - local.rider.ticks_left / f32::from(ticks);
            if local.action == expected {
                for (slot, min) in [0.30, 0.70].into_iter().enumerate() {
                    if p >= min && !tour.rider.transitions[slot] {
                        let label = match (mounting, slot) {
                            (true, 0) => "stirrup",
                            (true, _) => "swing-over",
                            (false, 0) => "swing-out",
                            _ => "touchdown",
                        };
                        capture(label, frame, local, ui, tour, commands);
                        tour.rider.transitions[slot] = true;
                        break;
                    }
                }
                return;
            }
            let foot = catalog
                .0
                .definition_id(local.content_ref)
                .is_some_and(|d| d.kind == DefinitionKind::Rider);
            if foot == mounting {
                return;
            }
            if tour.rider.transitions.contains(&false) {
                tour.missing.push("rider-transition-phase");
            }
            tour.rider.foot = foot;
            if foot {
                enter(tour, Step::Prepare);
                return;
            }
            if tour.rider.skin + 1 < roster::entries().len() {
                tour.rider.skin += 1;
                enter(tour, Step::Prepare);
            } else if tour.rider.family + 1 < FAMILY.len() {
                tour.rider.skin = 0;
                tour.rider.family += 1;
                enter(tour, Step::SetMount);
            } else {
                orders.give(Order::MoveTo(Position::new(STABLE.x_cm + 260, STABLE.z_cm)));
                enter(tour, Step::Restart);
            }
        }
        Step::Restart if t > 0.35 => {
            capture("moving", frame, local, ui, tour, commands);
            orders.give(Order::MoveTo(Position::new(STABLE.x_cm - 210, STABLE.z_cm)));
            enter(tour, Step::Reverse);
        }
        Step::Reverse if t > 0.45 => {
            capture("reversal", frame, local, ui, tour, commands);
            orders.cancel();
            enter(tour, Step::Stop);
        }
        Step::Stop if t > 0.45 => {
            capture("planted", frame, local, ui, tour, commands);
            tour.enter(Stage::Finish, now);
        }
        _ => {}
    }
}

impl Audit {
    pub(super) fn begin(&mut self, tail: bool, arsenal: bool) {
        self.first_weapon = if arsenal { 3 } else { 0 };
        self.weapon = self.first_weapon;
        if tail {
            self.family = FAMILY.len() - 1;
            self.skin = roster::entries().len() - 1;
        }
    }

    pub(super) fn restore(&mut self, settings: &mut crate::game::settings::SettingsState) {
        if let Some(prior) = self.prior.take() {
            settings.appearance = prior;
        }
    }
}

fn capture(
    label: &str,
    frame: &GameFrame,
    local: &super::super::RenderEntity,
    ui: &TourUi,
    tour: &OutpostTour,
    commands: &mut Commands,
) {
    let name = format!(
        "{}-{}-w{}-{label}.png",
        FAMILY[tour.rider.family], ui.settings.appearance, local.weapon_id
    );
    save(commands, &tour.dir, &name);
    let record = serde_json::json!({"frame":name,"server_tick":frame.server_tick,"action":local.action,
        "action_seq":local.action_seq,"content_ref":local.content_ref,"weapon":local.weapon_id,
        "aim":local.rider.aim,"parked":local.rider.parked,"remaining_ticks":local.rider.ticks_left,
        "facing_rad":local.facing_radians,"position_cm":[local.x_cm,local.z_cm],
        "landing_m":local.rider.landing.map(|p|[p.x,p.z]),
        "palm_error_mm":ui.perf.local_palm_error_mm, "active_leg_ik":ui.perf.active_leg_ik,"active_hand_ik":ui.perf.active_hand_ik});
    if let Ok(mut out) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(tour.dir.join("rider-matrix.ndjson"))
    {
        let _ = writeln!(out, "{record}");
    }
}
