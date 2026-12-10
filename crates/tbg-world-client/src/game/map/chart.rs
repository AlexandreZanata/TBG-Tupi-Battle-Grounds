//! Shaded survey relief, waterlines, buildings and anti-aliased trail ink.

use super::places::Landmark;
use crate::game::world_layout::{Layout, pond_signed_distance};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub(super) const PIXELS_PER_M: f32 = 5.;
struct Canvas {
    origin: Vec2,
    size: UVec2,
    pixels: Vec<u8>,
}

impl Canvas {
    /// Restrict each ink layer to its world bounds, including a small feather.
    fn layer(&mut self, bounds: Rect, f: impl Fn(Vec2) -> ([u8; 3], f32)) {
        let start = ((bounds.min - self.origin) * PIXELS_PER_M)
            .floor()
            .max(Vec2::ZERO)
            .as_uvec2()
            .min(self.size);
        let end = ((bounds.max - self.origin) * PIXELS_PER_M)
            .ceil()
            .max(Vec2::ZERO)
            .as_uvec2()
            .min(self.size);
        for y in start.y..end.y {
            for x in start.x..end.x {
                let at = self.origin + (Vec2::new(x as f32, y as f32) + 0.5) / PIXELS_PER_M;
                let (ink, alpha) = f(at);
                let i = ((y * self.size.x + x) * 4) as usize;
                for (base, ink) in self.pixels[i..i + 3].iter_mut().zip(ink) {
                    *base = (f32::from(*base)
                        + (f32::from(ink) - f32::from(*base)) * alpha.clamp(0., 1.))
                        as u8;
                }
            }
        }
    }
}

fn relief(p: Vec2, biome: tbg_world_core::content::RegionBiome) -> ([u8; 3], f32) {
    use tbg_world_core::content::RegionBiome;
    let ridge = (p.x * 0.049 + (p.y * 0.047).sin() * 1.85).sin()
        + (p.y * 0.086 + p.x * 0.035).sin() * 0.57
        + ((p.x - p.y) * 0.24).cos() * 0.12;
    let contour = ((ridge * 4.6).fract().abs() - 0.5).abs();
    let grid = (p / 10.).round() * 10. - p;
    let shade = ridge * 8. - (1. - contour / 0.065).max(0.) * 14.
        + if grid.abs().min_element() < 0.10 {
            5.
        } else {
            0.
        };
    let [r, g, b] = match biome {
        RegionBiome::Frontier => [55.0_f32, 78.0, 65.0],
        RegionBiome::Scorched => [62.0, 48.0, 44.0],
        RegionBiome::SandDesert => [146.0, 118.0, 74.0],
        RegionBiome::FrozenDesert => [138.0, 158.0, 174.0],
    };
    (
        [
            (r + shade).clamp(0., 255.) as u8,
            (g + shade).clamp(0., 255.) as u8,
            (b + shade).clamp(0., 255.) as u8,
        ],
        1.,
    )
}

/// A ranch pen on the chart (ADR-0051): a palisade outline around raked earth.
fn yard(area: Rect, at: Vec2) -> [u8; 3] {
    let edge = (at - area.min).min(area.max - at).min_element();
    let rake = ((at.x + at.y) * 1.6).sin() * 6.;
    if edge < 0.35 {
        [92, 66, 40]
    } else if edge < 0.65 {
        [178, 141, 92]
    } else {
        [(138. + rake) as u8, (117. + rake) as u8, (79. + rake) as u8]
    }
}

/// One dot per exhibit slot: filled where an animal is on show, a ring where the pen waits.
fn exhibit_marks(art: &mut Canvas, region: &tbg_world_core::content::RegionDefinition) {
    use tbg_world_core::content::PenStatus;
    let Some(ranch) = region.ranch() else {
        return;
    };
    for pen in ranch.pens() {
        let open = pen.status() == PenStatus::Open;
        for slot in pen.slots() {
            let p = slot.position();
            let c = Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01;
            art.layer(Rect::from_center_half_size(c, Vec2::splat(1.1)), |at| {
                let d = at.distance(c);
                let ink = if open {
                    [236, 196, 120]
                } else {
                    [214, 204, 180]
                };
                let alpha = if open || d > 0.45 { (0.9 - d) * 5. } else { 0. };
                (ink, alpha)
            });
        }
    }
}

pub(super) fn paint(
    layout: &Layout,
    places: &[Landmark],
    region: &tbg_world_core::content::RegionDefinition,
) -> (Image, Vec<u8>, UVec2) {
    let size = (layout.bounds.size() * PIXELS_PER_M)
        .ceil()
        .as_uvec2()
        .max(UVec2::ONE);
    let mut art = Canvas {
        origin: layout.bounds.min,
        size,
        pixels: vec![255; (size.x * size.y * 4) as usize],
    };
    let biome = region.biome();
    art.layer(layout.bounds, |p| relief(p, biome));
    let overlay = super::zones::ZoneOverlay::new(region);
    art.layer(layout.bounds, |at| overlay.ink(at));
    for place in places {
        let radius = place.radius;
        art.layer(
            Rect::from_center_half_size(place.at, Vec2::splat(radius + 1.)),
            |at| {
                let d = (at - place.at).length() / radius;
                (
                    place.data.ink,
                    if d < 0.96 {
                        0.16 + (1. - d) * 0.14
                    } else {
                        ((1.02 - d) / 0.06).clamp(0., 1.) * 0.65
                    },
                )
            },
        );
    }
    if let Some((c, r)) = layout.plaza {
        art.layer(Rect::from_center_half_size(c, Vec2::splat(r + 0.5)), |at| {
            ([174, 145, 98], (r + 0.25 - at.distance(c)) * 2.)
        });
    }
    let paths = layout
        .paths
        .iter()
        .flat_map(|path| path.windows(2).map(|leg| (leg[0], leg[1])));
    let roads = region
        .passages()
        .iter()
        .filter(|passage| !passage.is_portal())
        .map(|passage| {
            let from = crate::game::world_layout::rect(passage.trigger()).center();
            let (edge, _) = crate::game::world_layout::road_edge(layout.bounds, from);
            (from, edge)
        });
    for (from, to) in paths.chain(roads) {
        let delta = to - from;
        art.layer(Rect::from_corners(from, to).inflate(1.25), |at| {
            let t = ((at - from).dot(delta) / delta.length_squared().max(1e-6)).clamp(0., 1.);
            let d = at.distance(from + delta * t);
            let col = if d < 0.66 {
                [202, 174, 125]
            } else {
                [146, 127, 92]
            };
            (col, (1.25 - d) * 3.)
        });
    }
    for &water in &layout.water {
        art.layer(water.inflate(0.7), |at| {
            let d = pond_signed_distance(water, at);
            let color = if d > -0.42 {
                [131, 186, 173]
            } else if d > -1. {
                [78, 143, 143]
            } else {
                [49, 110, 122]
            };
            (color, (0.35 - d) * 3.)
        });
    }
    for &area in &layout.solids {
        art.layer(area, |at| {
            let h = ((at.x * 0.8 - at.y * 0.42).sin() * 7.) as i16;
            ([(48 + h) as u8, (59 + h) as u8, (52 + h) as u8], 0.94)
        });
    }
    for &area in &layout.buildings {
        art.layer(area, |at| {
            let edge = (at - area.min).min(area.max - at).min_element();
            let color = if edge < 0.30 {
                [63, 50, 35]
            } else if at.y < area.center().y {
                [207, 167, 107]
            } else {
                [148, 108, 68]
            };
            (color, 1.)
        });
    }
    for &area in &layout.fences {
        art.layer(area, |_| ([183, 148, 99], 1.));
    }
    for &area in &layout.enclosures {
        art.layer(area, |at| (yard(area, at), 1.));
    }
    exhibit_marks(&mut art, region);
    // An outlined shield distinguishes a sanctuary even without the green/red tint.
    for zone in region.safe_zones() {
        let center = crate::game::world_layout::rect(*zone).center();
        art.layer(Rect::from_center_half_size(center, Vec2::splat(2.)), |at| {
            let q = at - center;
            let contour =
                q.x.abs()
                    .max(q.x.abs() * 0.65 + q.y * 0.72)
                    .max(-q.y - 0.12);
            (
                [214, 230, 169],
                (1. - ((contour - 1.05) / 0.22).abs()).clamp(0., 1.),
            )
        });
    }
    // Permanent pin center lets a reader place an offset callout precisely on the chart.
    for place in places {
        art.layer(
            Rect::from_center_half_size(place.at, Vec2::splat(1.15)),
            |p| {
                let d = p.distance(place.at);
                (
                    if d < 0.50 {
                        place.data.ink
                    } else {
                        [35, 42, 35]
                    },
                    (1.02 - d) * 5.,
                )
            },
        );
    }
    let base_pixels = art.pixels.clone();
    let mut image = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        art.pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    (image, base_pixels, size)
}
