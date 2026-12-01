//! Sleek, discreet Dino Storm-inspired frontier HUD (ADR-0030).
//!
//! Replaces the bulky top-left debug block with a compact brass-framed frontier
//! crest: region pill + compass, stylized HP bar, active weapon badge with live
//! reload/cooldown gauge, token counter, top-center target bar (only when
//! targeting), optional collapsible `[H]` controls strip (hidden by default),
//! and a refined bottom-center Evolution/XP ribbon.

use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};
use tbg_world_core::{RegionId, preview_region_key};
use tbg_world_protocol::{EntityLife, ResultCode, RewardPhase, TransferPhase};

use super::{
    ClientStatus, GameCatalog, GameFrame,
    mount_profile::{WEAPONS, weapon_profile},
};
use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};

const PANEL_BG: Color = Color::srgba(0.08, 0.06, 0.05, 0.84);
const PANEL_BORDER: Color = Color::srgb(0.64, 0.49, 0.24);
const TEXT_IVORY: Color = Color::srgb(0.96, 0.91, 0.78);
const TEXT_MUTED: Color = Color::srgb(0.76, 0.72, 0.63);
const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.32);
const HP_FILL: Color = Color::srgb(0.78, 0.18, 0.16);
const HP_BG: Color = Color::srgba(0.22, 0.08, 0.08, 0.85);
const READY_FILL: Color = Color::srgb(0.26, 0.76, 0.46);
const RELOAD_FILL: Color = Color::srgb(0.94, 0.62, 0.18);
const FORM_NAMES: [&str; 4] = ["Juvenile", "Adult", "Alpha", "Elder"];

#[derive(Resource, Default)]
pub(super) struct ControlsHelpOpen(pub bool);

#[derive(Resource)]
pub(super) struct HudWeaponIcons(Vec<Handle<Image>>);

#[derive(Component)]
pub(super) struct RegionLabel;

#[derive(Component)]
pub(super) struct CompassLabel;

#[derive(Component)]
pub(super) struct HpFill;

#[derive(Component)]
pub(super) struct HpText;

#[derive(Component)]
pub(super) struct WeaponIcon;

#[derive(Component)]
pub(super) struct WeaponNameLabel;

#[derive(Component)]
pub(super) struct CooldownFill;

#[derive(Component)]
pub(super) struct TokensLabel;

#[derive(Component)]
pub(super) struct AlertBanner;

#[derive(Component)]
pub(super) struct HelpToggleButton;

#[derive(Component)]
pub(super) struct ControlsDrawer;

#[derive(Component)]
pub(super) struct TargetPlate;

#[derive(Component)]
pub(super) struct TargetNameLabel;

#[derive(Component)]
pub(super) struct TargetHpFill;

#[derive(Component)]
pub(super) struct TargetHpText;

#[derive(Component)]
pub(super) struct ProgressLabel;

#[derive(Component)]
pub(super) struct ProgressFill;

pub(super) fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.init_resource::<ControlsHelpOpen>();
    let weapon_icons: Vec<Handle<Image>> = WEAPONS
        .iter()
        .map(|w| asset_server.load(w.icon_path))
        .collect();
    let initial_icon = weapon_icons[0].clone();
    commands.insert_resource(HudWeaponIcons(weapon_icons));

    // 1. Sleek Top-Left Dino Storm Frontier Status Crest (compact 296 px wide).
    let root = commands
        .spawn((
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(14),
                top: px(14),
                width: px(296),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::axes(px(10), px(8)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(PANEL_BORDER),
        ))
        .id();

    // Row 1: Region badge | Compact compass | [?] help toggle
    let top_row = commands
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            },
            ChildOf(root),
        ))
        .id();

    commands.spawn((
        RegionLabel,
        Text::new("Connecting..."),
        TextFont::from_font_size(13.5),
        TextColor(TEXT_IVORY),
        ChildOf(top_row),
    ));

    let right_pills = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            },
            ChildOf(top_row),
        ))
        .id();

    commands.spawn((
        CompassLabel,
        Text::new(""),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(right_pills),
    ));

    let help_btn = commands
        .spawn((
            HelpToggleButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(6), px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.10, 0.92)),
            BorderColor::all(PANEL_BORDER),
            ChildOf(right_pills),
        ))
        .id();
    commands.spawn((
        Text::new("H"),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(help_btn),
    ));

    // Row 2: Compact crimson HP bar with clean centered numeric overlay
    let hp_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(16),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HP_BG),
            BorderColor::all(Color::srgba(0.55, 0.40, 0.22, 0.65)),
            ChildOf(root),
        ))
        .id();

    commands.spawn((
        HpFill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(100),
            ..default()
        },
        BackgroundColor(HP_FILL),
        ChildOf(hp_track),
    ));

    commands.spawn((
        HpText,
        Text::new("100 / 100"),
        TextFont::from_font_size(11.5),
        TextColor(Color::WHITE),
        ChildOf(hp_track),
    ));

    // Row 3: Equipped weapon 3D thumbnail + name + reload bar | Reward tokens
    let bottom_row = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
                ..default()
            },
            ChildOf(root),
        ))
        .id();

    let weapon_box = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                flex_grow: 1.0,
                ..default()
            },
            ChildOf(bottom_row),
        ))
        .id();

    let icon_frame = commands
        .spawn((
            Node {
                width: px(38),
                height: px(38),
                padding: UiRect::all(px(2)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.24, 0.19, 0.14, 0.96)),
            BorderColor::all(PANEL_BORDER),
            ChildOf(weapon_box),
        ))
        .id();
    commands.spawn((
        WeaponIcon,
        ImageNode::new(initial_icon),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(icon_frame),
    ));

    let weapon_col = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                flex_grow: 1.0,
                ..default()
            },
            ChildOf(weapon_box),
        ))
        .id();

    commands.spawn((
        WeaponNameLabel,
        Text::new("Besta Tupi"),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(weapon_col),
    ));

    let cd_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(5),
                border_radius: BorderRadius::all(px(2)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ChildOf(weapon_col),
        ))
        .id();
    commands.spawn((
        CooldownFill,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(READY_FILL),
        ChildOf(cd_track),
    ));

    let token_pill = commands
        .spawn((
            Node {
                padding: UiRect::axes(px(7), px(3)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.18, 0.14, 0.07, 0.90)),
            BorderColor::all(Color::srgba(0.84, 0.65, 0.25, 0.72)),
            ChildOf(bottom_row),
        ))
        .id();
    commands.spawn((
        TokensLabel,
        Text::new("0"),
        TextFont::from_font_size(12.0),
        TextColor(TEXT_GOLD),
        ChildOf(token_pill),
    ));

    // Transient single-line alert (passage / reconnect / asset status — hidden when idle)
    commands.spawn((
        AlertBanner,
        Text::new(""),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        Node {
            display: Display::None,
            ..default()
        },
        ChildOf(root),
    ));

    // 2. Collapsible [H] Controls Reference Card (hidden by default so gameplay stays open!)
    let help = commands
        .spawn((
            ControlsDrawer,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(14),
                top: px(114),
                width: px(266),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                padding: UiRect::axes(px(10), px(8)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(6)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.05, 0.04, 0.92)),
            BorderColor::all(PANEL_BORDER),
        ))
        .id();
    commands.spawn((
        Text::new(
            "Controles\n\
             WASD / Botao Dir.: Mover\n\
             Botao Esq. / Tab: Alvo\n\
             Espaco: Atirar  |  E: Morder\n\
             F: Montar / Desmontar\n\
             B: Bolsa  |  1-3: Armas\n\
             G: Casa da Montaria\n\
             F8: Lab Fisico  |  F11: Tela Cheia",
        ),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(help),
    ));

    // 3. Sleek Top-Center Target Health Plate (visible only while targeting a creature!)
    let target_plate = commands
        .spawn((
            TargetPlate,
            Node {
                position_type: PositionType::Absolute,
                top: px(14),
                left: percent(50),
                margin: UiRect::left(px(-115)),
                width: px(230),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(Color::srgb(0.76, 0.34, 0.22)),
        ))
        .id();

    commands.spawn((
        TargetNameLabel,
        Text::new("Target"),
        TextFont::from_font_size(12.5),
        TextColor(TEXT_IVORY),
        ChildOf(target_plate),
    ));

    let target_track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(14),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HP_BG),
            ChildOf(target_plate),
        ))
        .id();
    commands.spawn((
        TargetHpFill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb(0.86, 0.24, 0.18)),
        ChildOf(target_track),
    ));
    commands.spawn((
        TargetHpText,
        Text::new(""),
        TextFont::from_font_size(10.5),
        TextColor(Color::WHITE),
        ChildOf(target_track),
    ));

    // 4. Refined Bottom-Center Evolution & XP Ribbon
    let panel = commands
        .spawn((
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(16),
                left: percent(50),
                margin: UiRect::left(px(-175)),
                width: px(350),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(PANEL_BORDER),
        ))
        .id();
    commands.spawn((
        ProgressLabel,
        Text::new(""),
        TextFont::from_font_size(12.5),
        TextColor(TEXT_IVORY),
        ChildOf(panel),
    ));
    let track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(7),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ChildOf(panel),
        ))
        .id();
    commands.spawn((
        ProgressFill,
        Node {
            width: percent(0),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb(0.95, 0.68, 0.24)),
        ChildOf(track),
    ));
}

/// Toggle the collapsible `[H]` controls reference card via button or `H` key.
pub(super) fn toggle_help(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut open: ResMut<ControlsHelpOpen>,
    buttons: Query<&RelativeCursorPosition, With<HelpToggleButton>>,
    mut drawer: Single<&mut Node, With<ControlsDrawer>>,
) {
    let focused = window.single().is_ok_and(|w| w.focused);
    if focused && keys.just_pressed(KeyCode::KeyH) {
        open.0 = !open.0;
    }
    if focused && mouse.just_pressed(MouseButton::Left) {
        for cursor in &buttons {
            if cursor.cursor_over() {
                open.0 = !open.0;
            }
        }
    }
    let desired = if open.0 { Display::Flex } else { Display::None };
    if drawer.display != desired {
        drawer.display = desired;
    }
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(super) struct CrestNodes<'w, 's> {
    region_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
        ),
    >,
    compass_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<CompassLabel>,
            Without<RegionLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
        ),
    >,
    hp_fill: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
        ),
    >,
    hp_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<HpText>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
        ),
    >,
    weapon_icon: Single<'w, 's, &'static mut ImageNode, With<WeaponIcon>>,
    weapon_name: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<WeaponNameLabel>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
        ),
    >,
    cd_fill: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<CooldownFill>,
            Without<HpFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
        ),
    >,
    tokens_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TokensLabel>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
        ),
    >,
    alert: Single<
        'w,
        's,
        (&'static mut Text, &'static mut Node),
        (
            With<AlertBanner>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
        ),
    >,
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(super) struct TargetNodes<'w, 's> {
    plate: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<TargetPlate>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetHpFill>,
        ),
    >,
    name: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TargetNameLabel>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetHpText>,
        ),
    >,
    hp_fill: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<TargetHpFill>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
        ),
    >,
    hp_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TargetHpText>,
            Without<RegionLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
        ),
    >,
}

/// Update top-left Dino Storm crest, active weapon gauge, target plate, and transient alerts.
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<AssetCatalog>,
    gameplay: Res<GameCatalog>,
    icons: Res<HudWeaponIcons>,
    instances: Query<&AssetInstance>,
    mut crest: CrestNodes,
    mut target_ui: TargetNodes,
) {
    // Region pill
    let region_str = match frame.status {
        ClientStatus::Active => frame
            .region_id
            .and_then(region_name)
            .unwrap_or("TBG Origins")
            .to_owned(),
        other => other.label().to_owned(),
    };
    if crest.region_label.0 != region_str {
        crest.region_label.0 = region_str;
    }

    // Compact compass pill (`Forest 32m E`)
    let compass = compact_compass(&frame, &gameplay).unwrap_or_default();
    if crest.compass_label.0 != compass {
        crest.compass_label.0 = compass;
    }

    // Local player HP, weapon badge, and reload progress
    if let Some(player) = frame.entities.iter().find(|e| e.local) {
        let ratio = if player.max_hp > 0 {
            (player.hp as f32 / player.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        crest.hp_fill.width = percent(ratio * 100.0);
        let hp_str = if player.life == EntityLife::Defeated {
            "Derrotado - Renascendo...".to_owned()
        } else {
            format!("HP {} / {}", player.hp, player.max_hp)
        };
        if crest.hp_text.0 != hp_str {
            crest.hp_text.0 = hp_str;
        }

        let wp = weapon_profile(player.weapon_id);
        let w_idx = usize::from(wp.id).min(icons.0.len().saturating_sub(1));
        if crest.weapon_icon.image != icons.0[w_idx] {
            crest.weapon_icon.image = icons.0[w_idx].clone();
        }
        let cd_ticks = gameplay
            .0
            .mount()
            .weapon_by_id(player.weapon_id)
            .map_or(28, |w| w.cooldown_ticks())
            .max(1);
        let remaining = frame
            .server_tick
            .map_or(0, |tick| frame.attack_ready_tick.saturating_sub(tick));
        let ready_ratio = if remaining == 0 {
            1.0
        } else {
            (1.0 - remaining as f32 / f32::from(cd_ticks)).clamp(0.05, 1.0)
        };
        crest.cd_fill.0.width = percent(ready_ratio * 100.0);
        let is_reloading = player.action == super::sync::ACTION_RELOAD || remaining > 0;
        crest.cd_fill.1.0 = if is_reloading {
            RELOAD_FILL
        } else {
            READY_FILL
        };
        let label_str = if player.action == super::sync::ACTION_RELOAD {
            format!("{} | Recarregando", wp.display_name)
        } else {
            wp.display_name.to_owned()
        };
        if crest.weapon_name.0 != label_str {
            crest.weapon_name.0 = label_str;
        }
    }

    // Tokens pill
    let mut tok = format!("T$ {}", frame.wallet_balance.unwrap_or(0));
    if let Some(reward) = frame.reward
        && let RewardPhase::Committed(receipt) = reward.phase
    {
        tok.push_str(&format!(" (+{})", receipt.delta));
    }
    if crest.tokens_label.0 != tok {
        crest.tokens_label.0 = tok;
    }

    // Transient alert banner (shown ONLY when something actually needs attention)
    let banner_msg = alert_message(&frame, &catalog, &instances);
    if let Some(msg) = banner_msg {
        if crest.alert.0.0 != msg {
            crest.alert.0.0 = msg;
        }
        crest.alert.1.display = Display::Flex;
    } else if crest.alert.1.display != Display::None {
        crest.alert.1.display = Display::None;
    }

    // Top-center Target Health Plate
    if let Some(target) = frame
        .entities
        .iter()
        .find(|e| frame.target == Some((e.id, e.generation)))
    {
        let name = gameplay
            .0
            .definition_id(target.content_ref)
            .map_or_else(|| "Alvo".to_owned(), |id| display_name(id.key));
        if target_ui.name.0 != name {
            target_ui.name.0 = name;
        }
        let ratio = if target.max_hp > 0 {
            (target.hp as f32 / target.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        target_ui.hp_fill.width = percent(ratio * 100.0);
        let hp_str = format!("{} / {}", target.hp, target.max_hp);
        if target_ui.hp_text.0 != hp_str {
            target_ui.hp_text.0 = hp_str;
        }
        target_ui.plate.display = Display::Flex;
    } else if target_ui.plate.display != Display::None {
        target_ui.plate.display = Display::None;
    }
}

/// Form / species name, experience, and the Evolution progress ribbon.
pub(super) fn progress(
    frame: Res<GameFrame>,
    gameplay: Res<GameCatalog>,
    mut label: Single<&mut Text, With<ProgressLabel>>,
    mut fill: Single<&mut Node, With<ProgressFill>>,
) {
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let catalog = &gameplay.0;
    let stages = catalog.mount().evolution();
    let def_id = catalog.definition_id(local.content_ref);
    let on_foot =
        def_id.is_some_and(|id| id.kind == tbg_world_core::content::DefinitionKind::Rider);
    let stable_mount_name = def_id
        .filter(|id| id.kind == tbg_world_core::content::DefinitionKind::Mount)
        .and_then(|id| {
            super::mount_profile::STABLE_MOUNTS
                .iter()
                .find(|card| card.catalog_key == id.key && id.key != catalog.mount().key())
                .map(|card| card.display_name)
        });

    let form = super::catalog::form_index(catalog, local.content_ref).unwrap_or_else(|| {
        stages
            .iter()
            .take_while(|stage| stage.experience() <= frame.experience)
            .count()
    });
    let floor = form
        .checked_sub(1)
        .and_then(|index| stages.get(index))
        .map_or(0, |stage| stage.experience());
    let form_name = FORM_NAMES.get(form).copied().unwrap_or("Elder");
    let name = if on_foot {
        format!("A pe ({form_name} aguardando)")
    } else if let Some(custom) = stable_mount_name {
        custom.to_owned()
    } else {
        format!("Raptor {form_name}")
    };
    let (text, share) = match stages.get(form) {
        Some(next) => {
            let span = next.experience().saturating_sub(floor).max(1);
            let into = frame.experience.saturating_sub(floor).min(span);
            let next_name = FORM_NAMES.get(form + 1).copied().unwrap_or("Proximo");
            (
                format!(
                    "{name}  |  XP {} / {}  ({next_name})",
                    frame.experience,
                    next.experience()
                ),
                into as f32 / span as f32,
            )
        }
        None => (
            format!("{name}  |  XP {}  (Forma Maxima)", frame.experience),
            1.0,
        ),
    };
    if label.0 != text {
        label.0 = text;
    }
    let width = percent(share * 100.0);
    if fill.width != width {
        fill.width = width;
    }
}

fn compact_compass(frame: &GameFrame, gameplay: &GameCatalog) -> Option<String> {
    if !matches!(frame.status, ClientStatus::Active) {
        return None;
    }
    let player = frame.entities.iter().find(|e| e.local)?;
    let passage = frame
        .region_id
        .and_then(preview_region_key)
        .and_then(|key| gameplay.0.region(key))
        .and_then(|region| region.passages().first())?;
    let dest_short = match passage.destination_region() {
        "outer-forest" => "Floresta",
        "capital" => "Outpost",
        _ => return None,
    };
    let b = passage.trigger();
    let offset = Vec2::new(
        (b.min().x_cm as f32 + b.max().x_cm as f32) * 0.5 - player.x_cm,
        (b.min().z_cm as f32 + b.max().z_cm as f32) * 0.5 - player.z_cm,
    );
    let dirs = ["L", "SE", "S", "SO", "O", "NO", "N", "NE"];
    let dir = (offset.y.atan2(offset.x).to_degrees() / 45.0).round() as i32;
    let dist_m = offset.length() * 0.01;
    Some(format!(
        "{dest_short} {dist_m:.0}m {}",
        dirs[dir.rem_euclid(8) as usize]
    ))
}

fn alert_message(
    frame: &GameFrame,
    catalog: &AssetCatalog,
    instances: &Query<&AssetInstance>,
) -> Option<String> {
    if let Some(notice) = frame.passage {
        return Some(match notice.phase {
            TransferPhase::Pending => {
                let dest = RegionId::new(notice.destination_region_id)
                    .and_then(region_name)
                    .unwrap_or("destino");
                format!("Viajando para {dest}...")
            }
            TransferPhase::Rejected => "Passagem indisponivel".to_owned(),
            TransferPhase::Aborted => "Passagem interrompida".to_owned(),
        });
    }
    if matches!(frame.status, ClientStatus::Closed(_)) {
        return Some("Pressione R para reconectar".to_owned());
    }
    if let Some(ResultCode::StaleView | ResultCode::UnknownTarget) = frame.attack_result {
        return Some("Alvo fora de alcance".to_owned());
    }
    match catalog.state() {
        CatalogState::Loading => Some("Carregando modelos 3D...".to_owned()),
        CatalogState::Failed => Some("Registro de assets indisponivel".to_owned()),
        CatalogState::Ready
            if instances
                .iter()
                .any(|i| matches!(i.state, InstanceState::Fallback(_))) =>
        {
            Some("Aviso: modelo substituto ativo".to_owned())
        }
        CatalogState::Ready => None,
    }
}

const NAMES: &[(&str, &str)] = &[
    ("forest-creature", "Criatura da Floresta"),
    ("capybara", "Capivara"),
    ("capybara-juvenile", "Capivara Jovem"),
    ("capybara-elder", "Capivara Ancia"),
    ("toxodon", "Toxodonte"),
    ("toxodon-ancestral", "Toxodonte Ancestral"),
    ("carnotaurus-forest", "Carnotauro Verde"),
    ("carnotaurus-crimson", "Carnotauro Carmesim"),
    ("carnotaurus-obsidian", "Carnotauro Obsidiana"),
    ("ankylosaurus-moss", "Anquilossauro Musgo"),
    ("ankylosaurus-iron", "Anquilossauro Ferro"),
    ("ankylosaurus-ember", "Anquilossauro Brasa"),
];

pub(super) fn display_name(key: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|(known, _)| *known == key) {
        return (*name).to_owned();
    }
    let words = key.replace('-', " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn region_name(region: RegionId) -> Option<&'static str> {
    match preview_region_key(region)? {
        "capital" => Some("Explorer Outpost"),
        "outer-forest" => Some("Outer Forest"),
        _ => None,
    }
}
