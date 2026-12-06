//! Localized atlas key using the exact marker artwork drawn on the chart (`ADR-0057`).

use super::icons::MapIcons;
use crate::game::{i18n::Locale, settings::SettingsState};
use bevy::prelude::*;
#[derive(Component)]
pub(in crate::game) struct LegendText(&'static str, &'static str);

pub(super) fn setup(commands: &mut Commands, parent: Entity, icons: &MapIcons, locale: Locale) {
    for (key, pt, en) in [
        (
            "safe",
            "Zona Segura (Cidade / Santuário)",
            "Safe Zone (City / Sanctuary)",
        ),
        (
            "pvp",
            "Área Mista / Terras Sem Lei (PvP)",
            "Mixed Area / Lawless Lands (PvP)",
        ),
        (
            "world_event_center",
            "Evento Mundial disputável",
            "Disputable World Event",
        ),
        ("player", "Você", "You"),
        ("peer", "Explorador protegido", "Protected explorer"),
        (
            "peer-pvp",
            "Explorador em risco / Saque PvP",
            "At-risk explorer / PvP Loot",
        ),
        ("parked", "Montaria parada", "Parked mount"),
        ("creature", "Criatura", "Creature"),
        ("elite", "Elite", "Elite"),
        ("target", "Alvo", "Target"),
        ("passage", "Passagem entre setores", "Sector passage"),
        ("trail", "Destino / marco", "Destination / waypoint"),
    ] {
        let row = commands
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(7),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id();
        commands.spawn((
            icons.image(key),
            Node {
                width: px(22),
                height: px(22),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(row),
        ));
        commands.spawn((
            LegendText(pt, en),
            // `update` rewrites a legend only when the language changes, so it is built in it.
            Text::new(if locale == Locale::PtBr { pt } else { en }),
            TextFont::from_font_size(13.),
            TextColor(crate::game::hud::theme::TEXT_IVORY),
            ChildOf(row),
        ));
    }
}
pub(in crate::game) fn update(
    settings: Res<SettingsState>,
    mut labels: Query<(&LegendText, &mut Text)>,
    mut last: Local<Option<Locale>>,
) {
    let locale = settings.active_locale();
    if *last == Some(locale) {
        return;
    }
    *last = Some(locale);
    for (label, mut text) in &mut labels {
        text.0 = if locale == Locale::PtBr {
            label.0
        } else {
            label.1
        }
        .to_owned();
    }
}
