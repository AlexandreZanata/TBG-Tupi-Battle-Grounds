//! Auto-Farm decisions each frame (ADR-0049): stop on manual control, walk over a nearer drop
//! when collecting, otherwise engage the nearest live animal of a hunted species around the
//! explorer, setting aside one the chase cannot reach or hurt.

use std::collections::BTreeSet;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{
    Position,
    content::{Catalog, DefinitionKind},
};
use tbg_world_protocol::EntityLife;

use super::{AutoFarmState, FARM_RADIUS_M};
use crate::game::{
    GameCatalog, GameFrame, Session, input,
    orders::{Order, Orders},
    settings::SettingsState,
    stable::StableUiState,
    sync::huntable_life,
};

/// Another hunted animal must be this much nearer before the chase leaves the current one.
const SWITCH_MARGIN_CM: i64 = 600;

/// An animal the hunt may engage, as seen this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Prey {
    pub key: (u64, u64),
    pub distance_cm: i64,
    pub hp: u16,
}

/// The current target while it stays huntable, hunted and near; otherwise the nearest huntable
/// animal of any hunted species within `radius_m` of the explorer. A passive animal fleeing home
/// stays huntable, as the authority allows (ADR-0025). `eligible` drops set-aside animals and
/// anything the authority would refuse.
pub(in crate::game) fn pick_next_target(
    frame: &GameFrame,
    catalog: &Catalog,
    species: &BTreeSet<String>,
    radius_m: f32,
    eligible: impl Fn((u64, u64)) -> bool,
) -> Option<Prey> {
    let local = frame.entities.iter().find(|entity| entity.local)?;
    let radius_cm = (radius_m * 100.0) as i64;
    let (mut current, mut nearest) = (None::<Prey>, None::<Prey>);
    for entity in &frame.entities {
        let key = (entity.id, entity.generation);
        let hunted = catalog
            .definition_id(entity.content_ref)
            .is_some_and(|id| id.kind == DefinitionKind::Creature && species.contains(id.key));
        let huntable = huntable_life(catalog, entity.content_ref, entity.life);
        if entity.local || !huntable || !hunted || !eligible(key) {
            continue;
        }
        let prey = Prey {
            key,
            distance_cm: (entity.draw_x_cm - local.draw_x_cm)
                .hypot(entity.draw_z_cm - local.draw_z_cm) as i64,
            hp: entity.hp,
        };
        if frame.target == Some(key) && prey.distance_cm <= radius_cm * 3 / 2 {
            current = Some(prey);
        }
        if prey.distance_cm <= radius_cm
            && nearest.is_none_or(|best| prey.distance_cm < best.distance_cm)
        {
            nearest = Some(prey);
        }
    }
    match (current, nearest) {
        (Some(current), Some(near))
            if near.distance_cm + SWITCH_MARGIN_CM < current.distance_cm =>
        {
            Some(near)
        }
        (Some(current), _) => Some(current),
        (None, near) => near,
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn drive_autopilot(
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    panels: Query<(&RelativeCursorPosition, &Node)>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    stable: Res<StableUiState>,
    settings: Res<SettingsState>,
    map: Res<crate::game::map::TacticalMap>,
    interface: Res<crate::game::interfaces::InterfaceFocus>,
    look: Res<crate::game::camera_mode::Look>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut state: ResMut<AutoFarmState>,
) {
    // A region change ends the hunt; a frame without a region (a snapshot gap) does not.
    if frame.region_id.is_some() && state.last_region != frame.region_id {
        let moved = state.last_region.is_some();
        state.last_region = frame.region_id;
        if moved && state.hunting() {
            state.cancel();
            orders.cancel();
        }
    }
    if !state.hunting() {
        return;
    }

    let focused = !settings.open && window.single().is_ok_and(|w| w.focused);
    let manual_wasd = input::direction(&keys, focused) != (0, 0);
    // An Esc that closes an interface only closes it.
    let manual_esc =
        focused && !map.captures_input() && !interface.open && keys.just_pressed(KeyCode::Escape);
    let over_ui = panels
        .iter()
        .any(|(cursor, node)| node.display != Display::None && cursor.cursor_over());
    // In third person a right press may begin a camera drag: only a click that stays put cancels.
    let right_click = if look.first {
        clicks.just_pressed(MouseButton::Right)
    } else {
        look.orbit.clicked()
    };
    let manual_right_click = focused && !map.captures_input() && right_click && !over_ui;
    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let dead = local.life == EntityLife::Defeated;
    if manual_wasd || manual_esc || manual_right_click || stable.open || dead {
        state.cancel();
        if !manual_right_click {
            orders.cancel();
        }
        return;
    }

    let now = session.clock.elapsed();
    let at = Position::new(
        local.draw_x_cm.round() as i32,
        local.draw_z_cm.round() as i32,
    );
    let state = &mut *state;
    state.hunt.expire(now);
    let prey = pick_next_target(&frame, &catalog.0, &state.species, FARM_RADIUS_M, |key| {
        state.hunt.eligible(key) && session.sync.can_target(&catalog.0, key)
    });
    let drop = if state.collect {
        state.hunt.drop_to_collect(&frame.drops, at, now)
    } else {
        None
    };
    match (drop, prey) {
        // The loot of a kill lies at the explorer's feet, nearer than the next animal.
        (Some((spot, cm)), prey) if prey.is_none_or(|prey| cm < prey.distance_cm) => {
            state.hunt.forget_chase();
            if orders.order != Order::MoveTo(spot) {
                orders.give(Order::MoveTo(spot));
            }
        }
        (_, Some(prey)) => {
            state.hunt.pause_collecting();
            if state.hunt.stalled(prey.key, prey.distance_cm, prey.hp, now) {
                // Set aside: the next frame picks another animal.
                orders.cancel();
                return;
            }
            engage(&mut session, &catalog, &mut orders, prey.key, now);
        }
        // Nothing hunted in range: wait where the explorer stands until an animal comes near.
        _ => {
            if matches!(orders.order, Order::Engage(_)) {
                orders.cancel();
            }
        }
    }
}

fn engage(
    session: &mut Session,
    catalog: &GameCatalog,
    orders: &mut Orders,
    key: (u64, u64),
    now: std::time::Duration,
) {
    if session.sync.target() != Some(key) {
        session
            .sync
            .select_pointer_target(&catalog.0, Some(key), now);
    }
    // Close into the mount's reach: the weapon fires on the way, the dinosaur strikes in reach.
    if orders.order != Order::Engage(key) || !orders.melee_brawl {
        orders.give(Order::Engage(key));
        orders.melee_brawl = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{PresentedTravel, RenderEntity, RiderFrame};
    use tbg_world_core::RegionId;

    fn entity(id: u64, content_ref: u16, x_cm: f32, local: bool) -> RenderEntity {
        RenderEntity {
            id,
            generation: 1,
            content_ref,
            x_cm,
            z_cm: 0.0,
            draw_x_cm: x_cm,
            draw_z_cm: 0.0,
            travel: PresentedTravel::default(),
            facing_radians: 0.0,
            local,
            hp: 100,
            max_hp: 100,
            life: EntityLife::Live,
            action: 0,
            weapon_id: 0,
            action_seq: 0,
            confirmed_shot: None,
            rider: RiderFrame::default(),
            pvp_flags: 0,
            appearance: 0,
            level: 1,
            standing: 0,
        }
    }

    #[test]
    fn adr0057_autofarm_never_targets_live_players_in_red_zone() {
        let catalog = Catalog::shipped().unwrap();
        let rider_ref = (1u16..512)
            .find(|&r| {
                catalog
                    .definition_id(r)
                    .is_some_and(|id| id.kind == DefinitionKind::Rider)
            })
            .unwrap();
        let mount_ref = (1u16..512)
            .find(|&r| {
                catalog
                    .definition_id(r)
                    .is_some_and(|id| id.kind == DefinitionKind::Mount)
            })
            .unwrap();
        let creature_ref = (1u16..512)
            .find(|&r| {
                catalog
                    .definition_id(r)
                    .is_some_and(|id| id.kind == DefinitionKind::Creature)
            })
            .unwrap();
        let creature_key = catalog.definition_id(creature_ref).unwrap().key.to_owned();

        let mut frame = GameFrame::default();
        frame.region_id = RegionId::new(4); // Ancient Highlands Red Zone
        frame.entities = vec![
            entity(1, rider_ref, 0.0, true),
            // Live rival explorer & rival mount 1m away: MUST NEVER be selected!
            entity(2, rider_ref, 100.0, false),
            entity(3, mount_ref, 150.0, false),
            // Farther hunted wild creature 12m away: MUST be selected!
            entity(4, creature_ref, 1200.0, false),
        ];
        let mut species = BTreeSet::new();
        species.insert(creature_key);
        species.insert("explorer".to_owned());
        species.insert("raptor".to_owned());

        let picked = pick_next_target(&frame, &catalog, &species, 25.0, |_| true);
        assert_eq!(picked.map(|p| p.key), Some((4, 1)));

        // Without creatures present, Auto-Farm picks NOTHING even with adjacent rival players.
        frame.entities.pop();
        assert_eq!(
            pick_next_target(&frame, &catalog, &species, 25.0, |_| true),
            None
        );
    }
}
