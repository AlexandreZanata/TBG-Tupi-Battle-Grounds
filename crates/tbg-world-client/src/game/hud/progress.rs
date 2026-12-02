//! Bottom-center Evolution & experience progress ribbon (`ADR-0024`).

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::theme::TEXT_IVORY;
use crate::game::{GameCatalog, GameFrame, i18n, settings::SettingsState};

#[derive(Component)]
pub(in crate::game) struct ProgressLabel;

#[derive(Component)]
pub(in crate::game) struct ProgressFill;

pub(super) fn spawn_progress_ribbon(commands: &mut Commands, assets: &AssetServer) {
    let panel = commands
        .spawn((
            crate::game::hud::viewport::HudDock::BottomCentre,
            RelativeCursorPosition::default(),
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                bottom: vh(2.1),
                left: percent(50),
                margin: UiRect::left(px(-175)),
                width: px(350),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::axes(px(10), px(4)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
        ))
        .id();
    crate::game::hud::viewport::metal_frame(commands, panel, assets, "ui/field-kit/xp.png");
    commands.spawn((
        ProgressLabel,
        Text::new(""),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(panel),
    ));
    let track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(5),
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

/// Form / species name, experience, and the Evolution progress ribbon.
pub(in crate::game) fn progress(
    frame: Res<GameFrame>,
    gameplay: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut label: Single<&mut Text, With<ProgressLabel>>,
    mut fill: Single<&mut Node, With<ProgressFill>>,
) {
    let locale = settings.active_locale();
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
        .filter(|id| id.key != catalog.mount().key())
        .map(|id| i18n::display_name(locale, id.key));

    let form = crate::game::catalog::form_index(catalog, local.content_ref).unwrap_or_else(|| {
        stages
            .iter()
            .take_while(|stage| stage.experience() <= frame.experience)
            .count()
    });
    let floor = form
        .checked_sub(1)
        .and_then(|index| stages.get(index))
        .map_or(0, |stage| stage.experience());
    let form_name = i18n::form_name(locale, form);
    let name = if on_foot {
        i18n::tr(locale, i18n::TextKey::ProgressOnFoot).to_owned()
    } else if let Some(custom) = stable_mount_name {
        custom
    } else {
        format!("Raptor {form_name}")
    };
    let (text, share) = match stages.get(form) {
        Some(next) => {
            let span = next.experience().saturating_sub(floor).max(1);
            let into = frame.experience.saturating_sub(floor).min(span);
            let next_name = i18n::form_name(locale, form + 1);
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
            format!(
                "{name}  |  XP {}  ({})",
                frame.experience,
                i18n::tr(locale, i18n::TextKey::FormMax)
            ),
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
