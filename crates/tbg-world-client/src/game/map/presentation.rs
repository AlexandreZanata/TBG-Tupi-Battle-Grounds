//! The active survey viewport and localized atlas headings, legend and coordinates.

use super::{
    MapScale, MapSketch, TacticalMap, chart, fog,
    layout::{Caption, MapRoot, Readout, Sheet},
    radar::{self, RadarMaterial},
    window_bounds,
};
use crate::game::{
    GameCatalog, GameFrame,
    i18n::{self, Locale},
    settings::{MapButton, SettingsState},
};
use bevy::{prelude::*, ui_render::prelude::MaterialNode};

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    mut state: ResMut<TacticalMap>,
    catalog: Res<GameCatalog>,
    sketch: Option<ResMut<MapSketch>>,
    mut images: ResMut<Assets<Image>>,
    mut radar_materials: ResMut<Assets<RadarMaterial>>,
    mut roots: Query<(&MapRoot, &mut Node), Without<Sheet>>,
    mut sheets: Query<
        (
            &Sheet,
            Option<&mut ImageNode>,
            Option<&MaterialNode<RadarMaterial>>,
            &mut Node,
        ),
        Without<MapRoot>,
    >,
    settings: Res<SettingsState>,
    mut captions: Query<(&Readout, &mut Text)>,
    fresh: Query<(), Added<Readout>>,
    mut hud: Query<&mut Visibility, With<super::GameplayHud>>,
    mut previous: Local<
        Option<(
            Option<tbg_world_core::RegionId>,
            tbg_world_core::RegionId,
            Locale,
            bool,
            MapButton,
            u8,
            bool,
        )>,
    >,
) {
    // The atlas is built when the map opens, with its captions still to be written.
    if !fresh.is_empty() {
        *previous = None;
    }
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
    if sketch.art.is_some() {
        sketch.upload(&mut images);
    }
    let is_open = state.open;
    let active_sketch = state.chart_mut(&mut sketch);
    let active_fog = catalog
        .0
        .region_id(&active_sketch.region)
        .map(|rid| fog::FogView::from_frame(rid, active_sketch.bounds, frame.discovery.as_deref()));
    let (explored_pct, is_charted) = if let Some(ref f) = active_fog {
        active_sketch.apply_fog(&mut images, f);
        (f.explored_percent(), f.is_charted())
    } else {
        (0, false)
    };
    let sketch = &*active_sketch;
    let scale = if is_open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    let bounds = window_bounds(scale, &frame, sketch, &catalog.0);
    for (root, mut node) in &mut roots {
        let display = if root.0 == scale && bounds.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    let Some(window) = bounds else {
        return;
    };
    for (sheet, mut image_opt, mat_opt, mut node) in &mut sheets {
        if sheet.0 != scale {
            continue;
        }
        if let Some(ref mut image) = image_opt {
            if image.image != sketch.handle {
                image.image = sketch.handle.clone();
            }
            let rect = Some(Rect::from_corners(
                (window.min - sketch.bounds.min) * chart::PIXELS_PER_M,
                (window.max - sketch.bounds.min) * chart::PIXELS_PER_M,
            ));
            if image.rect != rect {
                image.rect = rect;
            }
        }
        if let Some(mat_node) = mat_opt {
            radar::sync_material(
                &mut radar_materials,
                &mat_node.0,
                &sketch.handle,
                sketch.bounds,
                window,
            );
        }
        let size = scale.sheet_size(window);
        if node.width != px(size.x) || node.height != px(size.y) {
            node.width = px(size.x);
            node.height = px(size.y);
        }
    }
    let locale = settings.active_locale();
    let Some(shown) = catalog.0.region(&sketch.region) else {
        return;
    };
    let Some(id) = catalog.0.region_id(shown.key()) else {
        return;
    };
    let current = (
        frame.region_id,
        id,
        locale,
        is_open,
        settings.map_button,
        explored_pct,
        is_charted,
    );
    let relabel = *previous != Some(current);
    *previous = Some(current);
    let pt = locale == Locale::PtBr;
    let region = i18n::region_name(locale, shown);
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
                            .map_or("", |p| p.name(locale));
                        format!("X {:.0}   Z {:.0}   {}", at.x, at.y, place)
                    })
            }
            Caption::Hint => if pt {
                "‹ ›  Setores     Clique para traçar rota     M  Fechar  ·  Esc  Cancelar"
            } else {
                "‹ ›  Sectors     Click to set a route     M  Close  ·  Esc  Cancel"
            }
            .to_owned(),
            Caption::SectorTravel => if pt { "Viajar para cá" } else { "Travel here" }.to_owned(),
            Caption::RouteButton => match (settings.map_button, pt) {
                (MapButton::Both, true) => "Rota · ambos os botões",
                (MapButton::Left, true) => "Rota · botão esquerdo",
                (MapButton::Right, true) => "Rota · botão direito",
                (MapButton::Both, false) => "Route · either button",
                (MapButton::Left, false) => "Route · left button",
                (MapButton::Right, false) => "Route · right button",
            }
            .to_owned(),
            Caption::SectorInfo => {
                let zone = match (shown.default_risk(), shown.red_zones().is_empty(), pt) {
                    (tbg_world_core::RiskTier::Green, _, true) => "Zona Segura",
                    (tbg_world_core::RiskTier::Green, _, false) => "Safe Zone",
                    (_, false, true) => "Área Mista e Sem Lei",
                    (_, false, false) => "Mixed & Lawless",
                    (_, true, true) => "Área Mista",
                    (_, true, false) => "Mixed Area",
                };
                let discovery = match (is_charted, pt) {
                    (true, true) => format!("Explorado {explored_pct}% · Carta"),
                    (true, false) => format!("Explored {explored_pct}% · Charted"),
                    (false, true) => format!("Explorado {explored_pct}%"),
                    (false, false) => format!("Explored {explored_pct}%"),
                };
                let fauna = shown
                    .species()
                    .iter()
                    .map(|species| i18n::display_name(locale, species.key()))
                    .collect::<Vec<_>>()
                    .join(", ");
                if fauna.is_empty() {
                    format!("{zone} · {discovery}")
                } else {
                    format!("{zone} · {discovery} · {fauna}")
                }
            }
            Caption::East => if pt { "L" } else { "E" }.to_owned(),
            Caption::West => if pt { "O" } else { "W" }.to_owned(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
