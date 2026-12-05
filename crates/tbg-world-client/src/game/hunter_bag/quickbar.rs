//! The equipped weapon strip: the claw slot (fight with the mount alone, ADR-0049), then the two
//! quick weapons with their real side renders and server-confirmed wear.

use super::{
    Action,
    live::{self, WearFill},
    model::{self, FieldSlot},
    tr,
    widgets::{AMBER, Kit, PAPER, abs, anchor},
};
use crate::{
    frontier_ui as theme,
    game::{GameFrame, i18n, mount_profile::WEAPONS},
};
use bevy::prelude::*;
use tbg_world_protocol::UNARMED_SLOT;

/// The claw slot's side: taller than a weapon slot, so it anchors the bar.
const CLAW: f32 = 88.;
/// Where the first weapon slot starts, after the claw slot.
const WEAPONS_X: f32 = 13. + CLAW + 8.;
/// The strip's width; the inspection card docks after it.
pub(super) const WIDTH: f32 = WEAPONS_X + 2. * 191. + 4. + 13.;
pub(super) const CLAW_ICON: &str = "ui/icons/dino_claw.png";
/// Wear below this share turns the quick-bar fill red; the inspection card turns red at zero.
const WARN: f32 = 0.3;

pub(super) fn paint(ui: &mut Kit, root: Entity, active: u8, bag_open: bool, frame: &GameFrame) {
    let base = ui.frame(root, anchor(0., 0., WIDTH, 114.));
    let bag = ui.node(base, abs(WIDTH - 95., 5., 80., 26.));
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
        abs(WEAPONS_X + 4., 10., 200., 20.),
    );
    claw(ui, base, frame);

    let field = model::field_slots(frame);
    for index in 0..2 {
        let slot = ui.slot(base, abs(WEAPONS_X + index as f32 * 195., 35., 191., 69.));
        let key = (index + 1).to_string();
        match field.get(index) {
            Some(FieldSlot::Armed(at, card)) => armed(ui, slot, &key, *at, card, frame),
            Some(FieldSlot::Weapon(weapon)) => {
                let selected = weapon.id == active;
                if selected {
                    ui.select(slot);
                }
                ui.target(slot, Action::Weapon(weapon.id));
                ui.keycap(slot, &key, selected, abs(8., 7., 22., 22.));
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
            None => {
                ui.line(
                    slot,
                    tr(ui.lang, "Espaço livre", "Empty slot"),
                    13.,
                    theme::SECONDARY,
                    abs(11., 25., 170., 20.),
                );
            }
        }
    }
}

/// The claw: put the weapon away and let the dinosaur fight alone (key Q).
fn claw(ui: &mut Kit, base: Entity, frame: &GameFrame) {
    let slot = ui.slot(base, abs(13., 13., CLAW, CLAW));
    let belt = frame.arsenal.as_deref();
    let selected = belt.is_some_and(|belt| belt.armed == UNARMED_SLOT);
    if selected {
        ui.select(slot);
    }
    if belt.is_some() {
        ui.target(slot, Action::Arm(UNARMED_SLOT));
    }
    ui.keycap(slot, "Q", selected, abs(6., 6., 20., 20.));
    ui.image(slot, CLAW_ICON, abs(19., 8., 50., 50.));
    let caption = ui.node(
        slot,
        Node {
            justify_content: JustifyContent::Center,
            ..abs(0., 62., CLAW - 2., 20.)
        },
    );
    ui.text(
        caption,
        tr(ui.lang, "Garra", "Claw"),
        14.,
        if selected { AMBER } else { PAPER },
        Node::default(),
    );
}

fn armed(
    ui: &mut Kit,
    slot: Entity,
    key: &str,
    at: u8,
    card: &tbg_world_protocol::WeaponCard,
    frame: &GameFrame,
) {
    let selected = model::armed(frame).is_some_and(|armed| armed.instance == card.instance);
    if selected {
        ui.select(slot);
    }
    ui.target(slot, Action::Arm(at));
    ui.keycap(slot, key, selected, abs(8., 7., 22., 22.));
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
    let track = ui.node(slot, abs(11., 62., 168., 4.));
    let fill = ui.bar(
        track,
        168.,
        3.,
        live::share(card),
        live::wear_color(card, WARN),
    );
    ui.cmds.entity(fill).insert(WearFill {
        slot: at,
        warn: WARN,
    });
}
