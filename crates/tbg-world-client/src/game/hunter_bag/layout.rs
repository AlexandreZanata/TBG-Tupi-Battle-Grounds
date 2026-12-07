//! Build the five-column satchel, centered TP-1 medallion hotbar, and FP-3 corner wings.

use super::{
    Action, HunterBagState, Locale,
    catalog::tr,
    detail,
    model::{self, Entry, PAGE, Tab},
    quickbar,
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

#[derive(Component)]
pub(super) struct BagLeftRoot;

#[derive(Component)]
pub(super) struct BagRightRoot;

pub(in crate::game) fn setup(mut commands: Commands) {
    commands.init_resource::<HunterBagState>();
    commands.spawn((
        crate::game::hud::viewport::HudDock::BottomCenter,
        BagRoot,
        GameplayHud,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            bottom: px(12),
            width: px(1),
            height: px(1),
            ..default()
        },
    ));
    commands.spawn((
        crate::game::hud::viewport::HudDock::BottomLeft,
        BagLeftRoot,
        GameplayHud,
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            bottom: px(12),
            display: Display::None,
            ..default()
        },
    ));
    commands.spawn((
        crate::game::hud::viewport::HudDock::BottomRight,
        BagRightRoot,
        GameplayHud,
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            bottom: px(12),
            display: Display::None,
            ..default()
        },
    ));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    commands: &mut Commands,
    (center_root, left_root, right_root): (Entity, Entity, Entity),
    assets: &AssetServer,
    font: &UiFont,
    l: Locale,
    state: &HunterBagState,
    first_person: bool,
    frame: &GameFrame,
    catalog: &GameCatalog,
    (active, reloading): (u8, bool),
    rows: &[Entry],
) {
    for entity in [center_root, left_root, right_root] {
        commands.entity(entity).despawn_related::<Children>();
    }
    let mut ui = Kit {
        cmds: commands,
        assets,
        font,
        lang: l,
        order: 0,
    };
    if state.open {
        drawer(&mut ui, center_root, state, frame, rows);
        let selected = state
            .inspected
            .as_ref()
            .and_then(|old| rows.iter().find(|e| e.same_item(old)));
        let belt = frame.arsenal.as_deref();
        let equipped = match belt {
            Some(b) => b
                .weapons
                .get(usize::from(b.armed))
                .map(|c| Entry::Armed(b.armed, c.weapon_id)),
            None => WEAPONS
                .get(usize::from(active))
                .map(|weapon| Entry::Weapon(weapon.id)),
        };
        let claw = belt.is_some_and(|b| b.armed == tbg_world_protocol::UNARMED_SLOT);
        if claw && selected.is_none() {
            detail::claw(&mut ui, center_root);
        } else if let Some(entry) = selected.or(equipped.as_ref()) {
            detail::paint(
                &mut ui,
                center_root,
                state,
                entry,
                (catalog, belt),
                (active, reloading),
            );
        }
    }
    quickbar::paint(
        &mut ui,
        center_root,
        left_root,
        right_root,
        first_person,
        active,
        state.open,
        frame,
        catalog,
    );
}

fn drawer(ui: &mut Kit, root: Entity, state: &HunterBagState, frame: &GameFrame, items: &[Entry]) {
    let l = ui.lang;
    let panel = ui.frame(root, anchor(-409., 108., 478., 366.));
    ui.title(
        panel,
        tr(l, "Bolsa do jogador", "Player Satchel"),
        23.,
        abs(19., 10., 390., 30.),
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
        let slot = ui.slot(
            panel,
            abs(
                20. + (i % 5) as f32 * 88.,
                84. + (i / 5) as f32 * 69.,
                83.,
                64.,
            ),
        );
        if let Some(e) = entry {
            if current {
                ui.select(slot);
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
                    11.,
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
            NAVIGATION,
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
