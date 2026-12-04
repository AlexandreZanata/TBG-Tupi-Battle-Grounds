//! Build a selected item's info card from the same definitions used by inventory and combat.

use super::{
    Locale,
    catalog::{self, QUESTS, RECIPES, tr},
    model::{Entry, read_item},
};
use crate::game::{GameCatalog, i18n, mount_profile::HUNTER_BAGS};

/// ECO04: a carried instance as the authority reports it: level, profile, wear, provenance.
fn instance(locale: Locale, card: &tbg_world_protocol::WeaponCard, armed: bool) -> String {
    let state = if card.durability == 0 {
        tr(
            locale,
            "Quebrada — repare no armeiro",
            "Broken — repair at the weaponsmith",
        )
    } else if armed {
        tr(locale, "Equipada", "Equipped")
    } else {
        tr(locale, "No cinto", "On the belt")
    };
    let level = if card.upgrade > 0 {
        format!("+{}  ·  ", card.upgrade)
    } else {
        String::new()
    };
    format!(
        "{level}{state}  ·  {} {}  ·  {:.0} m  ·  {}\n{} {}/{}",
        card.stats.damage,
        tr(locale, "dano", "damage"),
        card.stats.range_cm as f32 / 100.,
        crate::game::workshop::seconds(locale, card.stats.reload_ticks),
        tr(locale, "Durabilidade", "Durability"),
        card.durability,
        card.max_durability,
    )
}

pub(super) fn description(
    entry: &Entry,
    locale: Locale,
    game: &GameCatalog,
    active: u8,
    belt: Option<&tbg_world_protocol::ArsenalView>,
) -> String {
    if let Entry::Armed(slot, _) = entry
        && let Some(belt) = belt
        && let Some(card) = belt.weapons.get(usize::from(*slot))
    {
        return instance(locale, card, *slot == belt.armed);
    }
    if let Some(slot) = entry.weapon()
        && let Some(w) = game.0.mount().weapon_by_id(slot)
    {
        let label = if slot == active {
            tr(locale, "Equipada", "Equipped")
        } else {
            i18n::weapon_role(locale, slot)
        };
        return format!(
            "{label}  ·  {} {}  ·  {:.0} m",
            w.damage_hp(),
            tr(locale, "dano", "damage"),
            w.range_cm() as f32 / 100.
        );
    }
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
