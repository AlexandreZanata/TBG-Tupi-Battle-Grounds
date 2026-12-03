//! Build the five-column satchel, its quick weapons and the selected item's inspection card.

use super::{
    Action, HunterBagState, Locale,
    catalog::tr,
    detail,
    model::{self, Entry, PAGE, Tab},
    widgets::*,
};
use crate::game::{
    GameCatalog, GameFrame,
    i18n::{self, UiFont},
    map::GameplayHud,
    mount_profile::WEAPONS,
};
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct BagRoot;
pub(in crate::game) fn setup(mut commands: Commands) {
    commands.init_resource::<HunterBagState>();
    commands.spawn((
        crate::game::hud::viewport::HudDock::BottomLeft,
        BagRoot,
        GameplayHud,
        Node {
            position_type: PositionType::Absolute,
            left: vw(1.65),
            bottom: vh(2.2),
            width: px(1),
            height: px(1),
            ..default()
        },
    ));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    font: &UiFont,
    l: Locale,
    state: &HunterBagState,
    frame: &GameFrame,
    catalog: &GameCatalog,
    active: u8,
    rows: &[Entry],
) {
    commands.entity(root).despawn_related::<Children>();
    let mut ui = Kit {
        cmds: commands,
        assets,
        font,
        lang: l,
        order: 0,
    };
    if state.open {
        drawer(&mut ui, root, state, frame, rows);
    }
    quickbar(&mut ui, root, active, state, frame);
    let selected = state
        .inspected
        .as_ref()
        .and_then(|old| rows.iter().find(|e| e.same_item(old)));
    let equipped = WEAPONS
        .get(usize::from(active))
        .map(|weapon| Entry::Weapon(weapon.id));
    if let Some(entry) = selected.filter(|_| state.open).or(equipped.as_ref()) {
        item_card(&mut ui, root, state, entry, catalog, active);
    }
}
fn drawer(ui: &mut Kit, root: Entity, state: &HunterBagState, frame: &GameFrame, items: &[Entry]) {
    let l = ui.lang;
    let panel = ui.frame(
        root,
        anchor(0., 108., 478., 362.),
        "ui/field-kit/satchel.png",
    );
    ui.line(
        panel,
        tr(l, "BOLSA DO JOGADOR", "PLAYER SATCHEL"),
        18.,
        AMBER,
        abs(19., 13., 390., 24.),
    );
    let close = ui.node(panel, abs(424., 10., 35., 24.));
    ui.button(close, "×", Action::Toggle, false, 31.);
    let tabs = ui.node(
        panel,
        Node {
            column_gap: px(4),
            ..abs(18., 45., 445., 29.)
        },
    );
    for (i, tab) in Tab::ALL.into_iter().enumerate() {
        ui.button(
            tabs,
            tab.label(l),
            Action::Tab(tab),
            tab == state.tab,
            [109., 113., 102., 103.][i],
        );
    }
    let start = state.page * PAGE;
    for i in 0..PAGE {
        let entry = items.get(start + i);
        let current =
            entry.is_some_and(|e| state.inspected.as_ref().is_some_and(|old| old.same_item(e)));
        let slot = ui.panel(
            panel,
            abs(
                20. + (i % 5) as f32 * 88.,
                84. + (i / 5) as f32 * 69.,
                83.,
                64.,
            ),
            "ui/field-kit/slot.png",
        );
        if let Some(e) = entry {
            if current {
                ui.ring(slot, CYAN, 1.5);
            }
            ui.target(slot, Action::Inspect(start + i));
            ui.image(slot, e.icon(), abs(14., 4., 54., 54.));
            if let Entry::Material(_, qty, _) = e {
                ui.text(
                    slot,
                    format!("×{qty}"),
                    12.,
                    PAPER,
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(5),
                        bottom: px(3),
                        ..default()
                    },
                );
            }
            if matches!(state.tab, Tab::Equipment | Tab::Crafting | Tab::Quests) {
                let name = match e {
                    Entry::Weapon(w) => i18n::short_weapon_name(l, *w),
                    _ => e.title(l),
                };
                ui.line(
                    slot,
                    ellipsis(name, 14),
                    9.,
                    PAPER,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(5),
                        right: px(4),
                        bottom: px(3),
                        height: px(12),
                        ..default()
                    },
                );
            }
        }
    }
    let footer = ui.node(
        panel,
        Node {
            justify_content: JustifyContent::SpaceBetween,
            ..abs(19., 306., 440., 40.)
        },
    );
    if state.tab == Tab::Inventory {
        let stack = ui.node(
            footer,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                justify_content: JustifyContent::Center,
                ..default()
            },
        );
        let capacity = frame.inventory.as_ref().map(|v| (v.used_slots, v.capacity));
        let text = capacity.map_or_else(
            || tr(l, "Sincronizando bolsa…", "Syncing satchel…").to_owned(),
            |(n, total)| format!("{n} / {total} {}", tr(l, "espaços", "slots")),
        );
        ui.text(stack, text, 12., PAPER, Node::default());
        ui.bar(
            stack,
            110.,
            4.,
            capacity.map_or(0., |(n, t)| f32::from(n) / f32::from(t.max(1))),
            CYAN,
        );
        ui.button(footer, state.sort.label(l), Action::Sort, false, 72.);
    } else {
        let hint = match state.tab {
            Tab::Equipment => tr(l, "Arsenal e bolsas", "Arsenal and bags"),
            Tab::Crafting => tr(l, "Receitas de campo", "Field recipes"),
            Tab::Quests => tr(l, "Caderno de missões", "Quest journal"),
            _ => "",
        };
        let key = ui.node(footer, row());
        if matches!(state.tab, Tab::Crafting | Tab::Quests) {
            ui.image(
                key,
                if state.tab == Tab::Crafting {
                    "ui/field-kit/recipe.png"
                } else {
                    "ui/field-kit/codex.png"
                },
                Node {
                    width: px(27),
                    height: px(27),
                    ..default()
                },
            );
        }
        ui.text(key, hint, 13., PAPER, Node::default());
    }
    let pages = model::pages(frame, state.tab, items.len());
    if pages > 1 {
        let nav = ui.node(footer, row());
        if state.page > 0 {
            ui.button(nav, "‹", Action::Page(-1), false, 27.);
        }
        ui.text(
            nav,
            format!("{} / {pages}", state.page + 1),
            11.,
            PAPER,
            Node::default(),
        );
        if state.page + 1 < pages {
            ui.button(nav, "›", Action::Page(1), false, 27.);
        }
    }
}
fn quickbar(ui: &mut Kit, root: Entity, active: u8, state: &HunterBagState, frame: &GameFrame) {
    let l = ui.lang;
    let base = ui.frame(root, anchor(0., 0., 414., 99.), "ui/field-kit/quickbar.png");
    ui.line(
        base,
        tr(l, "ARMAS RÁPIDAS", "QUICK WEAPONS"),
        12.,
        AMBER,
        abs(17., 10., 296., 18.),
    );
    let toggle = ui.node(base, abs(323., 6., 72., 25.));
    ui.button(
        toggle,
        tr(l, "Bolsa [B]", "Bag [B]"),
        Action::Toggle,
        state.open,
        72.,
    );
    let weapons = model::field_slots(frame);
    for index in 0..2 {
        let slot = ui.panel(
            base,
            abs(14. + index as f32 * 195., 32., 189., 59.),
            "ui/field-kit/slot.png",
        );
        if let Some(model::FieldSlot::Item(key)) = weapons.get(index) {
            ui.image(slot, super::item_icon(key), abs(76., 3., 36., 36.));
            ui.line(
                slot,
                super::item_title(l, key),
                12.,
                PAPER,
                abs(12., 39., 170., 17.),
            );
            continue;
        }
        let Some(model::FieldSlot::Weapon(w)) = weapons.get(index) else {
            ui.line(
                slot,
                tr(l, "Espaço livre", "Empty slot"),
                11.,
                PAPER,
                abs(13., 23., 154., 18.),
            );
            continue;
        };
        let selected = w.id == active;
        if selected {
            ui.ring(slot, AMBER, 2.);
        }
        ui.target(slot, Action::Weapon(w.id));
        ui.image(slot, w.profile_path, abs(35., 2., 116., 41.4));
        ui.text(
            slot,
            (index + 1).to_string(),
            12.,
            AMBER,
            abs(9., 6., 15., 16.),
        );
        ui.line(
            slot,
            i18n::short_weapon_name(l, w.id),
            12.,
            PAPER,
            abs(12., 39., 170., 17.),
        );
    }
}
fn item_card(
    ui: &mut Kit,
    root: Entity,
    state: &HunterBagState,
    entry: &Entry,
    catalog: &GameCatalog,
    active: u8,
) {
    let l = ui.lang;
    let panel = ui.frame(root, anchor(422., 0., 305., 99.), "ui/field-kit/detail.png");
    if let Some(weapon) = entry.weapon().and_then(|id| WEAPONS.get(usize::from(id))) {
        ui.image(panel, weapon.profile_path, abs(11., 30., 96., 34.3));
    } else {
        ui.image(panel, entry.icon(), abs(12., 14., 63., 62.));
    }
    ui.line(panel, entry.title(l), 13., PAPER, abs(110., 10., 188., 30.));
    let equip = entry.weapon().is_some_and(|w| w != active)
        || matches!(entry,Entry::Bag(i) if *i!=state.active_bag);
    // The description wraps inside its own box and yields the corner to the equip button.
    let body = ui.node(
        panel,
        Node {
            overflow: Overflow::clip(),
            ..abs(110., 41., if state.open && equip { 98. } else { 184. }, 48.)
        },
    );
    ui.text(
        body,
        detail::description(entry, l, catalog, active),
        11.,
        Color::srgb(0.77, 0.80, 0.76),
        Node::default(),
    );
    if state.open && equip {
        let button = ui.node(panel, abs(209., 62., 77., 26.));
        ui.button(button, tr(l, "Equipar", "Equip"), Action::Equip, true, 77.);
    }
    if matches!(entry,Entry::Weapon(w) if *w==active)
        || matches!(entry,Entry::Bag(b) if *b==state.active_bag)
    {
        let marker = ui.node(panel, abs(15., 82., 52., 4.));
        ui.bar(marker, 52., 3., 1., AMBER);
    }
}
