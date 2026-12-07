//! Unified TP-1 center MMO medallion hotbar and FP-3 split combat/remedy corner wings.

use super::{
    Action,
    live::{self, HotbarXpFill, HotbarXpLabel, ReloadText, RemedyCooldown, WearFill},
    model::{self, FieldSlot},
    tr,
    widgets::{AMBER, Kit, PAPER},
};
use crate::{
    frontier_ui as theme,
    game::{
        GameCatalog, GameFrame, i18n,
        life::bag::remedies,
        mount_profile::{STABLE_MOUNTS, WEAPONS},
    },
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::UNARMED_SLOT;

pub(super) const CLAW_ICON: &str = "ui/icons/dino_claw.png";
pub(super) const STRIKE_ICON: &str = "ui/field-kit/predator_tooth.png";
pub(super) const SATCHEL_ICON: &str = "ui/field-kit/satchel.png";
const WARN: f32 = 0.3;

/// Render the centered TP-1 medallion hotbar or split FP-3 bottom-left/bottom-right wings.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    ui: &mut Kit,
    center_root: Entity,
    left_root: Entity,
    right_root: Entity,
    first_person: bool,
    active: u8,
    bag_open: bool,
    frame: &GameFrame,
    catalog: &GameCatalog,
) {
    if !first_person {
        paint_tp1_center(ui, center_root, active, bag_open, frame, catalog);
    } else {
        paint_fp3_left(ui, left_root, active, frame);
        paint_fp3_right(ui, right_root, bag_open, frame);
    }
}

fn dock_card(ui: &mut Kit, parent: Entity, node: Node) -> Entity {
    ui.cmds
        .spawn((
            node,
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BRONZE),
            RelativeCursorPosition::default(),
            ChildOf(parent),
        ))
        .id()
}

fn paint_tp1_center(
    ui: &mut Kit,
    root: Entity,
    active: u8,
    bag_open: bool,
    frame: &GameFrame,
    catalog: &GameCatalog,
) {
    let card = dock_card(
        ui,
        root,
        Node {
            position_type: PositionType::Absolute,
            left: px(-254),
            bottom: px(0),
            width: px(508),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            padding: UiRect::axes(px(10), px(7)),
            border: UiRect::all(px(1.4)),
            border_radius: BorderRadius::all(px(11)),
            ..default()
        },
    );

    // Top row: live weapon status on left + Mount XP gauge across center-right.
    let top = ui.node(
        card,
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(10),
            ..default()
        },
    );
    paint_reload_status(ui, top, active, frame);
    paint_xp_strip(ui, top);

    // Action bar row: [Q] [1] [2] [E]  (Medallion)  [5] [6] [7] [B]
    let bar = ui.node(
        card,
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: px(5),
            ..default()
        },
    );
    paint_combat_slots(ui, bar, 45., active, frame);
    paint_mount_medallion(ui, bar, frame, catalog);
    paint_remedy_slots(ui, bar, 45., bag_open, frame);
}

fn paint_fp3_left(ui: &mut Kit, root: Entity, active: u8, frame: &GameFrame) {
    let card = dock_card(
        ui,
        root,
        Node {
            width: px(236),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            padding: UiRect::axes(px(8), px(6)),
            border: UiRect::all(px(1.3)),
            border_radius: BorderRadius::all(px(9)),
            ..default()
        },
    );
    let top = ui.node(
        card,
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
    );
    paint_reload_status(ui, top, active, frame);
    let bar = ui.node(
        card,
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(5),
            ..default()
        },
    );
    paint_combat_slots(ui, bar, 44., active, frame);
}

fn paint_fp3_right(ui: &mut Kit, root: Entity, bag_open: bool, frame: &GameFrame) {
    let card = dock_card(
        ui,
        root,
        Node {
            width: px(236),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            padding: UiRect::axes(px(8), px(6)),
            border: UiRect::all(px(1.3)),
            border_radius: BorderRadius::all(px(9)),
            ..default()
        },
    );
    let top = ui.node(
        card,
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
    );
    ui.line(
        top,
        tr(ui.lang, "Suprimentos & Bolsa", "Supplies & Satchel"),
        10.5,
        theme::GOLD,
        Node {
            width: percent(100),
            height: px(14),
            ..default()
        },
    );
    let bar = ui.node(
        card,
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(5),
            ..default()
        },
    );
    paint_remedy_slots(ui, bar, 44., bag_open, frame);
}

fn paint_combat_slots(ui: &mut Kit, parent: Entity, size: f32, active: u8, frame: &GameFrame) {
    let belt = frame.arsenal.as_deref();
    let claw_selected = belt.is_some_and(|b| b.armed == UNARMED_SLOT);
    let claw_action = belt.map(|_| Action::Arm(UNARMED_SLOT));
    let claw = slot_box(ui, parent, size, "Q", claw_selected, claw_action);
    slot_icon(ui, claw, CLAW_ICON, size - 13.);

    let field = model::field_slots(frame);
    for idx in 0..2 {
        let key = if idx == 0 { "1" } else { "2" };
        match field.get(idx) {
            Some(FieldSlot::Armed(at, card)) => {
                let selected = model::armed(frame).is_some_and(|a| a.instance == card.instance);
                let slot = slot_box(ui, parent, size, key, selected, Some(Action::Arm(*at)));
                if let Some(w) = WEAPONS.get(usize::from(card.weapon_id)) {
                    slot_icon(ui, slot, w.icon_path, size - 13.);
                }
                if card.upgrade > 0 {
                    corner_badge(ui, slot, format!("+{}", card.upgrade), AMBER);
                }
                let track = ui.node(
                    slot,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(3),
                        right: px(3),
                        bottom: px(2),
                        height: px(3),
                        border_radius: BorderRadius::all(px(1.5)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                );
                ui.cmds.entity(track).insert(BackgroundColor(theme::DEEP));
                let fill = ui.bar(
                    track,
                    size - 8.,
                    3.,
                    live::share(card),
                    live::wear_color(card, WARN),
                );
                ui.cmds.entity(fill).insert(WearFill {
                    slot: *at,
                    warn: WARN,
                });
            }
            Some(FieldSlot::Weapon(weapon)) => {
                let selected = weapon.id == active;
                let slot = slot_box(
                    ui,
                    parent,
                    size,
                    key,
                    selected,
                    Some(Action::Weapon(weapon.id)),
                );
                slot_icon(ui, slot, weapon.icon_path, size - 13.);
            }
            Some(FieldSlot::Item(item_id)) => {
                let slot = slot_box(ui, parent, size, key, false, None);
                slot_icon(ui, slot, super::item_icon(item_id), size - 15.);
            }
            None => {
                slot_box(ui, parent, size, key, false, None);
            }
        }
    }

    let strike = slot_box(ui, parent, size, "E", false, Some(Action::Strike));
    slot_icon(ui, strike, STRIKE_ICON, size - 14.);
}

fn paint_remedy_slots(ui: &mut Kit, parent: Entity, size: f32, bag_open: bool, frame: &GameFrame) {
    let found = remedies(frame.inventory.as_ref());
    for (idx, key) in [(0usize, "5"), (1, "6"), (2, "7")] {
        let remedy = found.get(idx);
        let slot = slot_box(
            ui,
            parent,
            size,
            key,
            false,
            Some(Action::ConsumeRemedy(idx)),
        );
        if let Some(r) = remedy {
            slot_icon(ui, slot, super::item_icon(&r.item_id), size - 14.);
            corner_badge(ui, slot, format!("×{}", r.quantity), PAPER);
            let cd = ui
                .cmds
                .spawn((
                    RemedyCooldown { mount: r.mount },
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(2),
                        right: px(2),
                        top: px(15),
                        bottom: px(10),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border_radius: BorderRadius::all(px(4)),
                        display: Display::None,
                        ..default()
                    },
                    BackgroundColor(theme::DEEP.with_alpha(0.84)),
                    Text::new(""),
                    i18n::ui_text_font(ui.font, 11.5),
                    TextColor(AMBER),
                    TextLayout::default().with_no_wrap(),
                    ChildOf(slot),
                ))
                .id();
            let _ = cd;
        } else {
            ui.cmds
                .entity(slot)
                .insert(BackgroundColor(theme::DEEP.with_alpha(0.75)));
        }
    }
    let satchel = slot_box(ui, parent, size, "B", bag_open, Some(Action::Toggle));
    slot_icon(ui, satchel, SATCHEL_ICON, size - 13.);
}

fn paint_mount_medallion(ui: &mut Kit, parent: Entity, frame: &GameFrame, catalog: &GameCatalog) {
    let local = frame.entities.iter().find(|e| e.local);
    let def = local.and_then(|e| catalog.0.definition_id(e.content_ref));
    let on_foot = def.is_some_and(|d| d.kind == DefinitionKind::Rider);
    let icon_path = def
        .filter(|d| d.kind == DefinitionKind::Mount)
        .and_then(|d| {
            STABLE_MOUNTS
                .iter()
                .find(|m| m.catalog_key == d.key)
                .map(|m| m.icon_path)
        })
        .unwrap_or("ui/icons/raptor_forest.png");

    let ring = ui
        .cmds
        .spawn((
            Node {
                width: px(56),
                height: px(56),
                flex_shrink: 0.,
                padding: px(4).into(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::MAX,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(if on_foot {
                theme::DEEP
            } else {
                theme::SELECTED
            }),
            BorderColor::all(theme::GOLD),
            ChildOf(parent),
        ))
        .id();
    ui.target(ring, Action::ToggleMount);
    ui.image(
        ring,
        icon_path,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
    );
    let keycap = ui
        .cmds
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(1),
                padding: UiRect::horizontal(px(4)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(theme::DEEP.with_alpha(0.92)),
            BorderColor::all(theme::GOLD),
            ChildOf(ring),
        ))
        .id();
    ui.text(keycap, "F", 9.5, AMBER, Node::default());
}

fn paint_xp_strip(ui: &mut Kit, parent: Entity) {
    let track = ui
        .cmds
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(140),
                height: px(14),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(theme::DEEP),
            BorderColor::all(theme::BRONZE),
            ChildOf(parent),
        ))
        .id();
    ui.cmds.spawn((
        HotbarXpFill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(0),
            ..default()
        },
        BackgroundColor(theme::EXPERIENCE),
        ChildOf(track),
    ));
    ui.cmds.spawn((
        HotbarXpLabel,
        Text::new(""),
        i18n::ui_text_font(ui.font, 10.0),
        TextColor(PAPER),
        TextLayout::default().with_no_wrap(),
        TextShadow {
            offset: Vec2::splat(1.),
            color: Color::BLACK,
        },
        ChildOf(track),
    ));
}

fn paint_reload_status(ui: &mut Kit, parent: Entity, active: u8, frame: &GameFrame) {
    let belt = frame.arsenal.as_deref();
    let armed = belt.and_then(|b| b.weapons.get(usize::from(b.armed)));
    let weapon_id = armed.map_or(active, |c| c.weapon_id);
    let claw = belt.is_some_and(|b| b.armed == UNARMED_SLOT);
    let name = if claw {
        tr(ui.lang, "Garra", "Claw")
    } else {
        i18n::short_weapon_name(ui.lang, weapon_id)
    };
    let idle = format!("{name} · {}", tr(ui.lang, "Pronta", "Ready"));
    let busy = format!("{name} · {}", tr(ui.lang, "Recarregando…", "Reloading…"));
    let reloading = frame
        .entities
        .iter()
        .find(|e| e.local)
        .is_some_and(|e| e.action == crate::game::sync::ACTION_RELOAD);
    let line = ui
        .cmds
        .spawn((
            ReloadText {
                idle: idle.clone(),
                busy: busy.clone(),
            },
            Text::new(if reloading { &busy } else { &idle }),
            i18n::ui_text_font(ui.font, 10.5),
            TextColor(live::reload_color(reloading)),
            TextLayout::default().with_no_wrap(),
            ChildOf(parent),
        ))
        .id();
    let _ = line;
}

fn slot_box(
    ui: &mut Kit,
    parent: Entity,
    size: f32,
    key: &str,
    selected: bool,
    action: Option<Action>,
) -> Entity {
    let slot = ui.slot(
        parent,
        Node {
            position_type: PositionType::Relative,
            width: px(size),
            height: px(size),
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            overflow: Overflow::clip(),
            ..default()
        },
    );
    if selected {
        ui.select(slot);
    }
    if let Some(a) = action {
        ui.target(slot, a);
    }
    let cap = ui
        .cmds
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(2),
                top: px(2),
                min_width: px(14),
                height: px(14),
                padding: UiRect::horizontal(px(2)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(if selected {
                AMBER
            } else {
                theme::DEEP.with_alpha(0.90)
            }),
            BorderColor::all(if selected { AMBER } else { theme::BRONZE }),
            ZIndex(2),
            ChildOf(slot),
        ))
        .id();
    ui.text(
        cap,
        key,
        9.5,
        if selected {
            theme::DEEP
        } else {
            theme::GOLD_BRIGHT
        },
        Node::default(),
    );
    slot
}

fn slot_icon(ui: &mut Kit, slot: Entity, path: &'static str, icon_px: f32) {
    ui.image(
        slot,
        path,
        Node {
            width: px(icon_px),
            height: px(icon_px),
            ..default()
        },
    );
}

fn corner_badge(ui: &mut Kit, slot: Entity, label: String, color: Color) {
    let tag = ui
        .cmds
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(2),
                bottom: px(4),
                padding: UiRect::horizontal(px(3)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(theme::DEEP.with_alpha(0.86)),
            ZIndex(2),
            ChildOf(slot),
        ))
        .id();
    ui.text(tag, label, 9.5, color, Node::default());
}
