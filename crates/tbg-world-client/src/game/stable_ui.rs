//! Casa da Montaria (Mount Stable) proximity prompt & unlocked dinosaur switcher panel (ADR-0030).
//!
//! When the local player enters or approaches Casa da Montaria in Explorer Outpost,
//! displays a discreet Dino Storm-style prompt (`[G] Casa da Montaria — Trocar Dinossauro`).
//! Opening the panel displays real 3D Blender portrait photos of all 7 unlocked mounts
//! (`Raptor`, 3 `Carnotaurus`, 3 `Ankylosaurus`) and authoritatively swaps your dinosaur
//! (leaving your previous mount at the stable) via `IntentKind::SelectMount`.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{
    Position,
    content::{ContentId, DefinitionKind},
    preview_region_key,
};

use super::{GameCatalog, GameFrame, Link, Session, mount_profile::STABLE_MOUNTS, send};

const PANEL_BG: Color = Color::srgba(0.08, 0.06, 0.05, 0.92);
const CARD_BG: Color = Color::srgba(0.14, 0.10, 0.07, 0.95);
const BORDER_BRASS: Color = Color::srgb(0.68, 0.52, 0.25);
const BORDER_ACTIVE: Color = Color::srgb(0.98, 0.78, 0.30);
const TEXT_IVORY: Color = Color::srgb(0.96, 0.91, 0.78);
const TEXT_MUTED: Color = Color::srgb(0.75, 0.70, 0.60);
const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.30);

#[derive(Resource, Default)]
pub(super) struct StableUiState {
    pub in_zone: bool,
    pub open: bool,
    /// Pending mount catalog key requested via click or scripted tour.
    pub requested_mount: Option<&'static str>,
}

#[derive(Component)]
pub(super) struct StablePromptButton;

#[derive(Component)]
pub(super) struct StableModal;

#[derive(Component)]
pub(super) struct StableCloseButton;

#[derive(Component)]
pub(super) struct StableMountButton(&'static str);

pub(super) fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.init_resource::<StableUiState>();

    // 1. Proximity Prompt Banner above XP Ribbon (visible only inside Casa da Montaria yard!)
    let prompt = commands
        .spawn((
            StablePromptButton,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(76),
                left: percent(50),
                margin: UiRect::left(px(-175)),
                width: px(350),
                padding: UiRect::axes(px(14), px(8)),
                border: UiRect::all(px(1.8)),
                border_radius: BorderRadius::all(px(8)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.14, 0.10, 0.05, 0.92)),
            BorderColor::all(BORDER_ACTIVE),
        ))
        .id();
    commands.spawn((
        Text::new("[G] Casa da Montaria - Trocar Dinossauro"),
        TextFont::from_font_size(13.5),
        TextColor(TEXT_GOLD),
        ChildOf(prompt),
    ));

    // 2. Centered Mount Stable Selection Modal displaying all 7 unlocked 3D dinosaur photos!
    let modal = commands
        .spawn((
            StableModal,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(72),
                left: percent(50),
                margin: UiRect::left(px(-310)),
                width: px(620),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(16)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(10)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(BORDER_BRASS),
        ))
        .id();

    let header = commands
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(modal),
        ))
        .id();

    let title_col = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..default()
            },
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        Text::new("CASA DA MONTARIA - ESTABULO DO OUTPOST"),
        TextFont::from_font_size(16.0),
        TextColor(TEXT_GOLD),
        ChildOf(title_col),
    ));
    commands.spawn((
        Text::new("Deixe sua montaria atual no cercado e escolha qualquer dinossauro liberado para teste."),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_MUTED),
        ChildOf(title_col),
    ));

    let close_btn = commands
        .spawn((
            StableCloseButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(10), px(4)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        Text::new("Fechar [G]"),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(close_btn),
    ));

    // Grid of 7 Dinosaur Cards (4 top + 3 bottom)
    let grid = commands
        .spawn((
            Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(8),
                row_gap: px(8),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ChildOf(modal),
        ))
        .id();

    for mount in STABLE_MOUNTS {
        let icon: Handle<Image> = asset_server.load(mount.icon_path);
        let card = commands
            .spawn((
                StableMountButton(mount.catalog_key),
                RelativeCursorPosition::default(),
                Node {
                    width: px(140),
                    height: px(178),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(1.8)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
                ChildOf(grid),
            ))
            .id();

        commands.spawn((
            ImageNode::new(icon),
            Node {
                width: px(84),
                height: px(84),
                ..default()
            },
            ChildOf(card),
        ));
        commands.spawn((
            Text::new(mount.display_name),
            TextFont::from_font_size(11.5),
            TextColor(TEXT_IVORY),
            ChildOf(card),
        ));
        commands.spawn((
            Text::new(format!("{} | {}", mount.role, mount.hp_label)),
            TextFont::from_font_size(9.5),
            TextColor(TEXT_MUTED),
            ChildOf(card),
        ));
        commands.spawn((
            Text::new(mount.speed_label),
            TextFont::from_font_size(9.0),
            TextColor(TEXT_GOLD),
            ChildOf(card),
        ));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut state: ResMut<StableUiState>,
    mut bag: ResMut<super::hunter_bag_ui::HunterBagState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    prompt_btn: Query<&RelativeCursorPosition, With<StablePromptButton>>,
    close_btn: Query<&RelativeCursorPosition, With<StableCloseButton>>,
    mut mount_btns: Query<(
        &RelativeCursorPosition,
        &StableMountButton,
        &mut BorderColor,
    )>,
    mut prompt_node: Single<&mut Node, (With<StablePromptButton>, Without<StableModal>)>,
    mut modal_node: Single<&mut Node, (With<StableModal>, Without<StablePromptButton>)>,
) {
    // 1. Check whether local player stands inside the region's Casa da Montaria yard!
    let in_zone = frame
        .entities
        .iter()
        .find(|e| e.local)
        .zip(
            frame
                .region_id
                .and_then(preview_region_key)
                .and_then(|key| catalog.0.region(key))
                .and_then(|region| region.stable()),
        )
        .is_some_and(|(player, stable)| {
            stable.contains(Position::new(
                player.x_cm.round() as i32,
                player.z_cm.round() as i32,
            ))
        });

    state.in_zone = in_zone;
    if !in_zone {
        state.open = false;
    }

    let focused = window.single().is_ok_and(|w| w.focused);
    let clicked = focused && mouse.just_pressed(MouseButton::Left);
    if focused {
        if keys.just_pressed(KeyCode::KeyG) && in_zone {
            state.open = !state.open;
        }
        if keys.just_pressed(KeyCode::Escape) && state.open {
            state.open = false;
        }
    }
    if clicked {
        if in_zone && !state.open {
            for cursor in &prompt_btn {
                if cursor.cursor_over() {
                    state.open = true;
                }
            }
        } else if state.open {
            for cursor in &close_btn {
                if cursor.cursor_over() {
                    state.open = false;
                }
            }
            for (cursor, btn, _) in &mount_btns {
                if cursor.cursor_over() && in_zone {
                    state.requested_mount = Some(btn.0);
                }
            }
        }
    }

    if state.open && bag.open {
        bag.open = false;
    }

    // 2. Dispatch authoritative `SelectMount` to server!
    if let Some(mount_key) = state.requested_mount.take()
        && in_zone
        && let Some(ordinal) = catalog.0.content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: mount_key,
        })
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_select_mount(ordinal, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
            state.open = false;
        }
    }

    // 3. Update prompt & modal visibility + active mount card highlight!
    let show_prompt = if in_zone && !state.open {
        Display::Flex
    } else {
        Display::None
    };
    if prompt_node.display != show_prompt {
        prompt_node.display = show_prompt;
    }
    let show_modal = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    if modal_node.display != show_modal {
        modal_node.display = show_modal;
    }

    let active_mount_key = frame
        .entities
        .iter()
        .find(|e| e.local)
        .and_then(|e| catalog.0.definition_id(e.content_ref))
        .map(|id| id.key);

    for (cursor, btn, mut border) in &mut mount_btns {
        let is_current = active_mount_key.is_some_and(|key| {
            key == btn.0
                || (btn.0 == catalog.0.mount().key()
                    && catalog.0.mount().evolution().iter().any(|s| s.key() == key))
        });
        *border = BorderColor::all(if is_current || cursor.cursor_over() {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        });
    }
}
