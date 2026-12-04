//! Build a selected item's info card from the same definitions used by inventory and combat.

use super::{
    Action, HunterBagState, Locale,
    catalog::{self, QUESTS, RECIPES, tr},
    model::{Entry, read_item},
    widgets::{AMBER, Kit, PAPER, abs, anchor},
};
use crate::{
    frontier_ui as theme,
    game::{
        GameCatalog, i18n,
        mount_profile::{HUNTER_BAGS, WEAPONS},
    },
};
use bevy::prelude::*;
use tbg_world_protocol::ArsenalView;

const WIDTH: f32 = 332.;

pub(super) fn paint(
    ui: &mut Kit,
    root: Entity,
    bag: &HunterBagState,
    entry: &Entry,
    (catalog, belt): (&GameCatalog, Option<&ArsenalView>),
    (active, reloading): (u8, bool),
) {
    let l = ui.lang;
    let panel = ui.frame(root, anchor(422., 0., WIDTH, 114.));
    let card = match entry {
        Entry::Armed(slot, _) => belt.and_then(|belt| belt.weapons.get(usize::from(*slot))),
        _ => None,
    };
    let equipped = match entry {
        Entry::Armed(slot, _) => belt.is_some_and(|b| b.armed == *slot),
        Entry::Bag(id) => *id == bag.active_bag,
        _ => entry.weapon().is_some_and(|weapon| weapon == active),
    };
    let equip =
        bag.open && !equipped && (entry.weapon().is_some() || matches!(entry, Entry::Bag(_)));
    ui.title(panel, entry.title(l), 19., abs(112., 8., WIDTH - 126., 26.));

    if let Some(weapon) = entry.weapon().and_then(|id| WEAPONS.get(usize::from(id))) {
        ui.image(panel, weapon.profile_path, abs(9., 28., 94., 46.));
        if let Some(catalog_weapon) = catalog.0.mount().weapon_by_id(weapon.id) {
            let (damage, range_m, reload) = card.map_or_else(
                || {
                    (
                        catalog_weapon.damage_hp(),
                        catalog_weapon.range_cm() as f32 / 100.,
                        catalog_weapon.reload_ticks(),
                    )
                },
                |card| {
                    (
                        card.stats.damage,
                        card.stats.range_cm as f32 / 100.,
                        card.stats.reload_ticks,
                    )
                },
            );
            ui.line(
                panel,
                format!(
                    "{} {damage}  ·  {} {range_m:.0} m",
                    tr(l, "Dano", "Damage"),
                    tr(l, "Alcance", "Range")
                ),
                13.,
                PAPER,
                abs(112., 36., WIDTH - 123., 19.),
            );
            let reload = if reloading && equipped {
                i18n::tr(l, i18n::TextKey::ReloadingSuffix).to_owned()
            } else {
                format!(
                    "{} {}",
                    tr(l, "Recarga", "Reload"),
                    crate::game::workshop::seconds(l, reload)
                )
            };
            let color = if reloading && equipped {
                AMBER
            } else {
                theme::SECONDARY
            };
            ui.line(panel, reload, 12., color, abs(112., 55., 202., 17.));
        }
        if let Some(card) = card {
            wear(ui, panel, card, equip);
        } else if !equipped {
            ui.text(
                panel,
                i18n::weapon_role(l, weapon.id),
                12.,
                theme::SECONDARY,
                abs(112., 76., if equip { 124. } else { 207. }, 29.),
            );
        }
    } else {
        ui.image(panel, entry.icon(), abs(20., 16., 65., 65.));
        let body = ui.node(
            panel,
            Node {
                overflow: Overflow::clip(),
                ..abs(112., 36., WIDTH - 123., if equip { 42. } else { 66. })
            },
        );
        ui.text(
            body,
            description(entry, l, catalog),
            13.,
            theme::SECONDARY,
            Node::default(),
        );
    }
    if equipped {
        ui.line(
            panel,
            tr(l, "Equipado", "Equipped"),
            11.,
            AMBER,
            abs(15., 83., 90., 16.),
        );
    } else if equip {
        let button = ui.node(panel, abs(WIDTH - 88., 79., 76., 27.));
        ui.button(button, tr(l, "Equipar", "Equip"), Action::Equip, true, 76.);
    }
}

fn wear(ui: &mut Kit, panel: Entity, card: &tbg_world_protocol::WeaponCard, equip: bool) {
    let l = ui.lang;
    let color = if card.durability == 0 {
        theme::DANGER
    } else {
        AMBER
    };
    let wear = if card.durability == 0 {
        tr(l, "Quebrada", "Broken")
    } else {
        tr(l, "Durabilidade", "Durability")
    };
    let value = format!("{wear} {}/{}", card.durability, card.max_durability);
    let width = if equip { WIDTH - 214. } else { WIDTH - 126. };
    ui.line(panel, value, 12., color, abs(112., 74., width, 16.));
    let track = ui.node(panel, abs(112., 96., width, 5.));
    let share = f32::from(card.durability) / f32::from(card.max_durability.max(1));
    ui.bar(track, width, 5., share, color);
}

fn description(entry: &Entry, locale: Locale, game: &GameCatalog) -> String {
    match entry {
        Entry::Material(id, qty, _) => read_item(id).map_or_else(
            || format!("{qty} ×"),
            |i| {
                format!(
                    "{}  ·  {} × {}\n{} {}  ·  {} {}",
                    catalog::category(locale, &i.category),
                    qty,
                    tr(locale, "na bolsa", "in bag"),
                    tr(locale, "Pilha máxima", "Stack limit"),
                    i.max_stack,
                    i.base_value,
                    tr(locale, "TC de valor", "TC value")
                )
            },
        ),
        Entry::Bag(b) => format!(
            "{}  ·  {} {}",
            tr(locale, "Bolsa de equipamento", "Equipment bag"),
            HUNTER_BAGS[usize::from(*b)].capacity,
            tr(locale, "espaços", "slots")
        ),
        Entry::Recipe(i) => {
            let r = &RECIPES[*i];
            let inputs = r
                .inputs
                .iter()
                .map(|n| format!("{} ×{}", catalog::item_title(locale, &n.item_id), n.qty))
                .collect::<Vec<_>>()
                .join(" · ");
            format!(
                "{} {}  ·  {} {}  ·  ×{}\n{inputs}",
                tr(locale, "Nível", "Level"),
                r.required_level,
                r.cost_tokens,
                "TC",
                r.output_qty
            )
        }
        Entry::Quest(i) => {
            let q = &QUESTS[*i];
            let goals = q
                .objectives
                .iter()
                .map(|o| {
                    let label = match o.kind.as_str() {
                        "CollectItem" | "CraftItem" => {
                            catalog::item_title(locale, &o.target_id).to_owned()
                        }
                        "VisitRegion" => game
                            .0
                            .region(&o.target_id)
                            .map(|r| i18n::region_name(locale, r).to_owned())
                            .unwrap_or_else(|| o.target_id.replace('-', " ")),
                        _ => i18n::display_name(locale, &o.target_id.replace('_', "-")),
                    };
                    format!("{label} ×{}", o.required_count)
                })
                .collect::<Vec<_>>()
                .join(" · ");
            format!("{goals}\n{} XP  ·  {} TC", q.reward_xp, q.reward_tokens)
        }
        Entry::Weapon(_) | Entry::Armed(..) => String::new(),
    }
}
