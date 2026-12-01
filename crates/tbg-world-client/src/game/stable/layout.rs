//! UI node tree construction for the Casa da Montaria prompt and 7-mount modal.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::super::mount_profile::STABLE_MOUNTS;
use super::{
    BORDER_ACTIVE, BORDER_BRASS, CARD_BG, PANEL_BG, StableCloseButton, StableModal,
    StableMountButton, StablePromptButton, StableUiState, TEXT_GOLD, TEXT_IVORY, TEXT_MUTED,
};

pub(in crate::game) fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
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
