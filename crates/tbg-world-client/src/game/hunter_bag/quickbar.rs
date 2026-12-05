//! The equipped weapon strip uses the real side renders and server-confirmed wear.

use super::{
    Action,
    model::{self, FieldSlot},
    tr,
    widgets::{AMBER, Kit, PAPER, abs, anchor},
};
use crate::{
    frontier_ui as theme,
    game::{GameFrame, i18n, mount_profile::WEAPONS},
};
use bevy::prelude::*;

pub(super) fn paint(ui: &mut Kit, root: Entity, active: u8, bag_open: bool, frame: &GameFrame) {
    let base = ui.frame(root, anchor(0., 0., 414., 114.));
    let bag = ui.node(base, abs(319., 5., 80., 26.));
    ui.button(
        bag,
        tr(ui.lang, "Bolsa [B]", "Bag [B]"),
        Action::Toggle,
        bag_open,
        80.,
    );
    ui.line(
        base,
        tr(ui.lang, "Armas rápidas", "Quick Weapons"),
        13.,
        theme::SECONDARY,
        abs(17., 10., 240., 20.),
    );

    let field = model::field_slots(frame);
    for index in 0..2 {
        let slot = ui.slot(base, abs(13. + index as f32 * 195., 35., 191., 69.));
        match field.get(index) {
            Some(FieldSlot::Armed(at, card)) => armed(ui, slot, index, *at, card, frame),
            Some(FieldSlot::Weapon(weapon)) => {
                let selected = weapon.id == active;
                if selected {
                    ui.select(slot);
                }
                ui.target(slot, Action::Weapon(weapon.id));
                ui.keycap(slot, index, selected, abs(8., 7., 22., 22.));
                ui.image(slot, weapon.profile_path, abs(48., 4., 130., 43.));
                ui.title(
                    slot,
                    i18n::short_weapon_name(ui.lang, weapon.id),
                    17.,
                    abs(11., 43., 170., 23.),
                );
            }
            Some(FieldSlot::Item(key)) => {
                ui.image(slot, super::item_icon(key), abs(81., 4., 36., 36.));
                ui.line(
                    slot,
                    super::item_title(ui.lang, key),
                    14.,
                    PAPER,
                    abs(11., 43., 170., 20.),
                );
            }
            None => ui.line(
                slot,
                tr(ui.lang, "Espaço livre", "Empty slot"),
                13.,
                theme::SECONDARY,
                abs(11., 25., 170., 20.),
            ),
        }
    }
}

fn armed(
    ui: &mut Kit,
    slot: Entity,
    index: usize,
    at: u8,
    card: &tbg_world_protocol::WeaponCard,
    frame: &GameFrame,
) {
    let selected = model::armed(frame).is_some_and(|armed| armed.instance == card.instance);
    if selected {
        ui.select(slot);
    }
    ui.target(slot, Action::Arm(at));
    ui.keycap(slot, index, selected, abs(8., 7., 22., 22.));
    if let Some(weapon) = WEAPONS.get(usize::from(card.weapon_id)) {
        ui.image(slot, weapon.profile_path, abs(48., 4., 130., 43.));
    }
    let name = i18n::short_weapon_name(ui.lang, card.weapon_id);
    let broken = card.durability == 0;
    let name = match (card.upgrade, broken) {
        (_, true) => format!("{name} · {}", tr(ui.lang, "Quebrada", "Broken")),
        (0, false) => name.to_owned(),
        (level, false) => format!("{name} +{level}"),
    };
    if broken {
        ui.line(slot, name, 14., theme::DANGER, abs(11., 42., 170., 20.));
    } else {
        ui.title(slot, name, 17., abs(11., 42., 170., 21.));
    }
    let share = f32::from(card.durability) / f32::from(card.max_durability.max(1));
    let color = if share < 0.3 { theme::DANGER } else { AMBER };
    let track = ui.node(slot, abs(11., 62., 168., 4.));
    ui.bar(track, 168., 3., share, color);
}
