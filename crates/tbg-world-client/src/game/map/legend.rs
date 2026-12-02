//! Localized atlas key using the exact marker artwork drawn on the chart.

use super::icons::MapIcons;
use crate::game::{i18n::Locale, settings::SettingsState};
use bevy::prelude::*;
#[derive(Component)]
pub(in crate::game) struct LegendText(&'static str, &'static str);

pub(super) fn setup(commands: &mut Commands, parent: Entity, icons: &MapIcons) {
    for (key, pt, en) in [
        ("safe", "Zona segura", "Safe zone"),
        ("pvp", "Zona PvP", "PvP zone"),
        ("player", "Você", "You"),
        ("peer", "Explorador em zona segura", "Explorer in safe zone"),
        ("peer-pvp", "Explorador em zona PvP", "Explorer in PvP zone"),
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
            Text::new(en),
            TextFont::from_font_size(12.),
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
