//! The mount's Evolution and experience gauge in the explorer unit frame (`ADR-0024`).

use bevy::prelude::*;

use crate::frontier_ui::{DEEP, EXPERIENCE};
use crate::game::{GameCatalog, GameFrame, i18n, settings::SettingsState};
use tbg_world_core::content::EvolutionStage;

#[derive(Component)]
pub(in crate::game) struct ProgressLabel;

#[derive(Component)]
pub(in crate::game) struct ProgressFill;

/// The gauge sits under the health bar, next to the portrait of the mount it describes.
pub(super) fn spawn_gauge(commands: &mut Commands, vitals: Entity) {
    let track = commands
        .spawn((
            super::crest::CrestPart::ProgressTrack,
            Node {
                width: percent(100),
                height: px(15),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(DEEP),
            BorderColor::all(Color::srgba(0.72, 0.55, 0.24, 0.62)),
            ChildOf(vitals),
        ))
        .id();
    commands.spawn((
        ProgressFill,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(0),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_top(vec![
            ColorStop::auto(Color::srgb(0.62, 0.40, 0.10)),
            ColorStop::auto(EXPERIENCE),
        ])),
        ChildOf(track),
    ));
    commands.spawn((
        ProgressLabel,
        Text::new(""),
        Node {
            padding: UiRect::horizontal(px(4)),
            border_radius: BorderRadius::all(px(3)),
            ..default()
        },
        BackgroundColor(DEEP.with_alpha(0.86)),
        TextFont::from_font_size(11.0),
        TextColor(Color::WHITE),
        TextLayout::default().with_no_wrap(),
        TextShadow {
            offset: Vec2::splat(1.),
            color: Color::srgba(0., 0., 0., 0.8),
        },
        ChildOf(track),
    ));
}

/// The name shown beside the portrait: the ridden mount and its form, or the walking explorer.
pub(super) fn unit_name(frame: &GameFrame, gameplay: &GameCatalog, locale: i18n::Locale) -> String {
    let catalog = &gameplay.0;
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return String::new();
    };
    let Some(id) = catalog.definition_id(local.content_ref) else {
        return String::new();
    };
    match id.kind {
        tbg_world_core::content::DefinitionKind::Rider => {
            i18n::tr(locale, i18n::TextKey::ProgressOnFoot).to_owned()
        }
        tbg_world_core::content::DefinitionKind::Mount if id.key != catalog.mount().key() => {
            i18n::display_name(locale, id.key)
        }
        _ => format!(
            "Raptor {}",
            i18n::form_name(locale, line(frame, gameplay, local.content_ref).1)
        ),
    }
}

/// True for a Casa da Montaria mount that keeps its species and has no form to reach.
fn keeps_species(gameplay: &GameCatalog, content_ref: u16) -> bool {
    let catalog = &gameplay.0;
    catalog
        .definition_id(content_ref)
        .is_some_and(|id| id.kind == tbg_world_core::content::DefinitionKind::Mount)
        && crate::game::catalog::form_index(catalog, content_ref).is_none()
}

/// The Evolution stages of the line ridden (or left waiting) and the form on screen, or the one
/// the experience has earned while on foot.
fn line<'a>(
    frame: &GameFrame,
    gameplay: &'a GameCatalog,
    ridden: u16,
) -> (&'a [EvolutionStage], usize) {
    let catalog = &gameplay.0;
    let (stages, on_screen) = crate::game::catalog::mount_line(catalog, ridden)
        .map_or((catalog.mount().evolution(), None), |(stages, form)| {
            (stages, Some(form))
        });
    let local_mounted = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .is_some_and(|local| local.content_ref == ridden);
    let form = on_screen.filter(|_| local_mounted).unwrap_or_else(|| {
        stages
            .iter()
            .take_while(|stage| stage.experience() <= frame.experience)
            .count()
    });
    (stages, form)
}

/// Experience toward the next Evolution form, written inside the gauge.
pub(in crate::game) fn progress(
    frame: Res<GameFrame>,
    gameplay: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut ridden: Local<Option<u16>>,
    mut label: Single<&mut Text, With<ProgressLabel>>,
    mut fill: Single<&mut Node, With<ProgressFill>>,
) {
    let locale = settings.active_locale();
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let mounted = gameplay
        .0
        .definition_id(local.content_ref)
        .is_some_and(|id| id.kind == tbg_world_core::content::DefinitionKind::Mount);
    if mounted {
        *ridden = Some(local.content_ref);
    }
    // On foot the gauge keeps describing the mount left waiting.
    if keeps_species(&gameplay, ridden.unwrap_or(local.content_ref)) {
        let text = format!("XP {}", frame.experience);
        if label.0 != text {
            label.0 = text;
        }
        if fill.width != percent(0) {
            fill.width = percent(0);
        }
        return;
    }
    let (stages, form) = line(&frame, &gameplay, ridden.unwrap_or(local.content_ref));
    let floor = form
        .checked_sub(1)
        .and_then(|index| stages.get(index))
        .map_or(0, |stage| stage.experience());
    let (text, share) = match stages.get(form) {
        Some(next) => {
            let span = next.experience().saturating_sub(floor).max(1);
            let into = frame.experience.saturating_sub(floor).min(span);
            (
                format!(
                    "XP {} / {}  ·  {}",
                    frame.experience,
                    next.experience(),
                    i18n::form_name(locale, form + 1)
                ),
                into as f32 / span as f32,
            )
        }
        None => (
            format!(
                "XP {}  ·  {}",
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
