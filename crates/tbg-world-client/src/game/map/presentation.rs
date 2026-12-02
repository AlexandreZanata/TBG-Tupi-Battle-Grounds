//! The active survey viewport and localized atlas headings, legend and coordinates.

use super::{
    MapScale, MapSketch, TacticalMap, chart,
    layout::{Caption, MapRoot, Readout, Sheet},
    window_bounds,
};
use crate::game::{
    GameFrame,
    i18n::{self, Locale},
    settings::SettingsState,
};
use bevy::prelude::*;

pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    state: Res<TacticalMap>,
    sketch: Option<ResMut<MapSketch>>,
    mut images: ResMut<Assets<Image>>,
    mut roots: Query<(&MapRoot, &mut Node), Without<Sheet>>,
    mut sheets: Query<(&Sheet, &mut ImageNode, &mut Node), Without<MapRoot>>,
    settings: Res<SettingsState>,
    mut captions: Query<(&Readout, &mut Text)>,
    mut hud: Query<&mut Visibility, With<super::GameplayHud>>,
    mut previous: Local<Option<(Option<tbg_world_core::RegionId>, Locale)>>,
) {
    let visibility = if state.open {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut surface in &mut hud {
        surface.set_if_neq(visibility);
    }
    let Some(mut sketch) = sketch else {
        return;
    };
    if let Some(art) = sketch.art.take() {
        sketch.handle = images.add(art);
    }
    let scale = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let bounds = window_bounds(scale, &frame, &sketch);
    for (root, mut node) in &mut roots {
        node.display = if root.0 == scale && bounds.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    let Some(window) = bounds else {
        return;
    };
    for (sheet, mut image, mut node) in &mut sheets {
        if sheet.0 != scale {
            continue;
        }
        if image.image != sketch.handle {
            image.image = sketch.handle.clone();
        }
        image.rect = Some(Rect::from_corners(
            (window.min - sketch.bounds.min) * chart::PIXELS_PER_M,
            (window.max - sketch.bounds.min) * chart::PIXELS_PER_M,
        ));
        let size = window.size() * (scale.extent() / window.size().max_element());
        node.width = px(size.x);
        node.height = px(size.y);
    }
    let locale = settings.active_locale();
    let current = (frame.region_id, locale);
    let relabel = *previous != Some(current);
    *previous = Some(current);
    let pt = locale == Locale::PtBr;
    let region = frame
        .region_id
        .and_then(|id| i18n::region_name(locale, id))
        .unwrap_or("");
    for (caption, mut text) in &mut captions {
        if !relabel && !matches!(caption.0, Caption::Location) {
            continue;
        }
        let value = match caption.0 {
            Caption::Title(MapScale::Full) => {
                if pt {
                    format!("Mapa tático  /  {region}")
                } else {
                    format!("Tactical map  /  {region}")
                }
            }
            Caption::Title(MapScale::Mini) => region.to_owned(),
            Caption::Location => {
                frame
                    .entities
                    .iter()
                    .find(|e| e.local)
                    .map_or_else(String::new, |e| {
                        let at = Vec2::new(e.draw_x_cm, e.draw_z_cm) * 0.01;
                        let place = sketch
                            .places
                            .iter()
                            .find(|p| p.at.distance(at) <= p.radius)
                            .map_or("", |p| p.kind.name(locale));
                        format!("X {:.0}   Z {:.0}   {}", at.x, at.y, place)
                    })
            }
            Caption::Hint => if pt {
                "Clique no mapa para traçar uma rota.     M / Esc   Fechar"
            } else {
                "Click the map to set a route.     M / Esc   Close"
            }
            .to_owned(),
            Caption::Legend => {
                let mut entries = sketch
                    .places
                    .iter()
                    .map(|p| format!("{}   {}", p.kind.symbol(), p.kind.name(locale)))
                    .collect::<Vec<_>>()
                    .join("\n");
                entries.push_str(if pt {"\n\n▲   Você\n●   Explorador\n•    Criatura\n♦   Elite\n□   Montaria parada\n◊   Alvo\n×    Destino"} else {"\n\n▲   You\n●   Explorer\n•    Creature\n♦   Elite\n□   Parked mount\n◊   Target\n×    Destination"});
                entries
            }
            Caption::East => if pt { "L" } else { "E" }.to_owned(),
            Caption::West => if pt { "O" } else { "W" }.to_owned(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
