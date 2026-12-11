//! Authoritative map fog-of-war queries and change-gated texture compositor (`ADR-0064`, `F3`).
//! Unvisited uncharted pixels render in dark cartographic fog; purchased regional charts reveal
//! terrain, roads, buildings and landmarks in warm sepia vellum; walked cells reveal full vibrant
//! map detail and live entity/event markers.

use std::ops::Range;

use bevy::prelude::*;
use tbg_world_core::{DISCOVERY_CELL_CM, RegionId};
use tbg_world_protocol::{DiscoveryView, RegionDiscovery};

const UNKNOWN_PIXEL: [u8; 4] = [22, 27, 24, 255];
pub(super) const ATLAS_UNKNOWN: Color =
    Color::srgb_u8(UNKNOWN_PIXEL[0], UNKNOWN_PIXEL[1], UNKNOWN_PIXEL[2]);

/// Read-only view over one region's authoritative discovery state.
pub(super) struct FogView<'a> {
    region_id: u16,
    origin_m: Vec2,
    cell_m: f32,
    cols: u16,
    rows: u16,
    charted: bool,
    bits: &'a [u8],
}

impl<'a> FogView<'a> {
    pub(super) fn from_frame(
        region_id: RegionId,
        bounds: Rect,
        view: Option<&'a DiscoveryView>,
    ) -> Self {
        let rid = u16::try_from(region_id.get()).unwrap_or(0);
        let cell_m = view.map_or(DISCOVERY_CELL_CM as f32 * 0.01, |v| {
            f32::from(v.cell_size_cm.max(100)) * 0.01
        });
        let found: Option<&'a RegionDiscovery> =
            view.and_then(|v| v.regions.iter().find(|r| r.region_id == rid));
        match found {
            Some(r) => Self {
                region_id: rid,
                origin_m: bounds.min,
                cell_m,
                cols: r.cols,
                rows: r.rows,
                charted: r.charted,
                bits: &r.visited_bits,
            },
            None => Self {
                region_id: rid,
                origin_m: bounds.min,
                cell_m,
                cols: 0,
                rows: 0,
                charted: false,
                bits: &[],
            },
        }
    }

    pub(super) fn is_charted(&self) -> bool {
        self.charted
    }

    pub(super) fn has_survey(&self) -> bool {
        self.charted || self.bits.iter().any(|bits| *bits != 0)
    }

    fn bit(&self, col: i32, row: i32) -> bool {
        if col < 0 || row < 0 || col >= i32::from(self.cols) || row >= i32::from(self.rows) {
            return false;
        }
        let idx = (row as usize) * usize::from(self.cols) + (col as usize);
        let byte_idx = idx / 8;
        self.bits
            .get(byte_idx)
            .is_some_and(|b| (*b & (1u8 << (idx & 7))) != 0)
    }

    /// True if `world_m` lies inside a cell walked by the explorer.
    pub(super) fn is_walked(&self, world_m: Vec2) -> bool {
        if self.cols == 0 || self.rows == 0 {
            return false;
        }
        let col = ((world_m.x - self.origin_m.x) / self.cell_m).floor() as i32;
        let row = ((world_m.y - self.origin_m.y) / self.cell_m).floor() as i32;
        self.bit(col, row)
    }

    /// True if static geography and landmarks at `world_m` are visible (walked OR bought chart).
    pub(super) fn is_surveyed(&self, world_m: Vec2) -> bool {
        self.charted || self.is_walked(world_m)
    }

    /// Walked exploration percentage (`0..=100`).
    pub(super) fn explored_percent(&self) -> u8 {
        let total = usize::from(self.cols) * usize::from(self.rows);
        if total == 0 {
            return 0;
        }
        let count: usize = self.bits.iter().map(|b| b.count_ones() as usize).sum();
        ((count.min(total) * 100) / total) as u8
    }

    /// Deterministic FNV-1a signature for change-gated texture recompositing (`F3`).
    pub(super) fn signature(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, byte: u8| {
            *h ^= u64::from(byte);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for b in self.region_id.to_le_bytes() {
            mix(&mut h, b);
        }
        for b in self.cols.to_le_bytes() {
            mix(&mut h, b);
        }
        for b in self.rows.to_le_bytes() {
            mix(&mut h, b);
        }
        mix(&mut h, u8::from(self.charted));
        for &b in self.bits {
            mix(&mut h, b);
        }
        h
    }
}

/// Composite fog of war / charted sepia overlay over `base` RGBA8 pixels into `out`.
/// Uses bilinear cell-center interpolation with smoothstep feathering for organic reveal edges.
pub(super) fn composite(
    base: &[u8],
    out: &mut [u8],
    size: UVec2,
    origin_m: Vec2,
    pixels_per_m: f32,
    fog: &FogView<'_>,
) {
    debug_assert_eq!(base.len(), out.len());
    let w = size.x as usize;
    let h = size.y as usize;
    if w == 0 || h == 0 {
        return;
    }
    let base = &base.as_chunks::<4>().0[..w * h];
    let out = &mut out.as_chunks_mut::<4>().0[..w * h];
    if fog.cols == 0 || fog.rows == 0 {
        if fog.charted {
            for (y, (source, target)) in base
                .chunks_exact(w)
                .zip(out.chunks_exact_mut(w))
                .enumerate()
            {
                paint_span(source, target, &[], (0, y), 0.0, true, Quad::Unwalked);
            }
        } else {
            out.fill(UNKNOWN_PIXEL);
        }
        return;
    }

    let inv_ppm = 1.0 / pixels_per_m;
    let inv_cell = 1.0 / fog.cell_m;
    let columns = Axis::sample(w, origin_m.x, fog.origin_m.x, inv_ppm, inv_cell);
    let rows = Axis::sample(h, origin_m.y, fog.origin_m.y, inv_ppm, inv_cell);

    let mut quads = Vec::with_capacity(columns.spans.len());
    for row in rows.spans {
        quads.clear();
        quads.extend(columns.spans.iter().map(|col| Quad::sample(fog, col, &row)));
        for y in row.pixels {
            let offset = y * w;
            for (col, &quad) in columns.spans.iter().zip(&quads) {
                let range = offset + col.pixels.start..offset + col.pixels.end;
                paint_span(
                    &base[range.clone()],
                    &mut out[range],
                    &columns.fractions[col.pixels.clone()],
                    (col.pixels.start, y),
                    rows.fractions[y],
                    fog.charted,
                    quad,
                );
            }
        }
    }
}

struct Axis {
    fractions: Vec<f32>,
    spans: Vec<CellSpan>,
}

struct CellSpan {
    cell: i32,
    pixels: Range<usize>,
    finite_fraction: bool,
}

impl Axis {
    fn sample(count: usize, origin: f32, grid_origin: f32, inv_ppm: f32, inv_cell: f32) -> Self {
        let mut fractions = Vec::with_capacity(count);
        let mut spans: Vec<CellSpan> = Vec::new();
        for pixel in 0..count {
            // Match the original f32 operations and rounding at each cell-center boundary.
            let world = origin + (pixel as f32 + 0.5) * inv_ppm;
            let grid = (world - grid_origin) * inv_cell - 0.5;
            let cell = grid.floor() as i32;
            let fraction = (grid - cell as f32).clamp(0.0, 1.0);
            let finite_fraction = fraction.is_finite();
            fractions.push(fraction);
            if let Some(span) = spans.last_mut()
                && span.cell == cell
                && span.finite_fraction == finite_fraction
            {
                span.pixels.end = pixel + 1;
            } else {
                spans.push(CellSpan {
                    cell,
                    pixels: pixel..pixel + 1,
                    finite_fraction,
                });
            }
        }
        Self { fractions, spans }
    }
}

#[derive(Clone, Copy)]
enum Quad {
    Unwalked,
    Walked,
    Feathered([f32; 4]),
    NonFinite,
}

impl Quad {
    fn sample(fog: &FogView<'_>, col: &CellSpan, row: &CellSpan) -> Self {
        if !col.finite_fraction || !row.finite_fraction {
            return Self::NonFinite;
        }
        let c0 = col.cell;
        let r0 = row.cell;
        let c1 = c0.saturating_add(1);
        let r1 = r0.saturating_add(1);
        let bits = [
            fog.bit(c0, r0),
            fog.bit(c1, r0),
            fog.bit(c0, r1),
            fog.bit(c1, r1),
        ];
        match bits {
            [false, false, false, false] => Self::Unwalked,
            [true, true, true, true] => Self::Walked,
            _ => Self::Feathered(bits.map(|bit| f32::from(u8::from(bit)))),
        }
    }
}

fn paint_span(
    base: &[[u8; 4]],
    out: &mut [[u8; 4]],
    fractions: &[f32],
    (x, y): (usize, usize),
    fy: f32,
    charted: bool,
    quad: Quad,
) {
    match quad {
        Quad::Unwalked if !charted => out.fill(UNKNOWN_PIXEL),
        Quad::Unwalked => {
            for (dx, (target, &source)) in out.iter_mut().zip(base).enumerate() {
                *target = blend_pixel(source, x + dx, y, true, 0.0);
            }
        }
        Quad::Walked => {
            for (target, &[r, g, b, _]) in out.iter_mut().zip(base) {
                *target = [r, g, b, 255];
            }
        }
        Quad::Feathered([b00, b10, b01, b11]) => {
            for (dx, ((target, &source), &fx)) in
                out.iter_mut().zip(base).zip(fractions).enumerate()
            {
                let top = b00 + (b10 - b00) * fx;
                let bot = b01 + (b11 - b01) * fx;
                let v = top + (bot - top) * fy;
                let t = ((v - 0.18) / 0.54).clamp(0.0, 1.0);
                let walk_blend = t * t * (3.0 - 2.0 * t);
                *target = blend_pixel(source, x + dx, y, charted, walk_blend);
            }
        }
        // A NaN interpolation fraction previously cast all three blended channels to zero.
        Quad::NonFinite => out.fill([0, 0, 0, 255]),
    }
}

fn blend_pixel([br, bg, bb, _]: [u8; 4], x: usize, y: usize, charted: bool, walk: f32) -> [u8; 4] {
    if walk >= 0.995 {
        return [br, bg, bb, 255];
    }

    let (ur, ug, ub) = if charted {
        // The warm vellum stays legible and distinct from walked live territory.
        let luma = 0.299 * f32::from(br) + 0.587 * f32::from(bg) + 0.114 * f32::from(bb);
        let hatch = if (x + y) % 14 == 0 { -6.0 } else { 0.0 };
        let sr = (f32::from(br) * 0.42 + luma * 0.62 + 12.0 + hatch).clamp(0.0, 255.0);
        let sg = (f32::from(bg) * 0.42 + luma * 0.54 + 6.0 + hatch).clamp(0.0, 255.0);
        let sb = (f32::from(bb) * 0.38 + luma * 0.40 - 4.0 + hatch).clamp(0.0, 255.0);
        (sr, sg, sb)
    } else {
        // Match the atlas backing so unseen land reveals no rectangular tile outlines.
        let [r, g, b, _] = UNKNOWN_PIXEL;
        (f32::from(r), f32::from(g), f32::from(b))
    };

    [
        (ur + (f32::from(br) - ur) * walk) as u8,
        (ug + (f32::from(bg) - ug) * walk) as u8,
        (ub + (f32::from(bb) - ub) * walk) as u8,
        255,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::{DISCOVERY_RADIUS_CM, DiscoveryGrid, Position, content::Catalog};
    use tbg_world_protocol::DiscoveryResult;

    #[test]
    fn adr0064_fog_view_distinguishes_fogged_charted_and_walked_pixels() {
        let catalog = Catalog::shipped().expect("shipped catalog");
        let region = catalog.region("outer-forest").expect("outer-forest");
        let core_bounds = region.bounds();
        let bounds = Rect::new(
            core_bounds.min().x_cm as f32 / 100.0,
            core_bounds.min().z_cm as f32 / 100.0,
            core_bounds.max().x_cm as f32 / 100.0,
            core_bounds.max().z_cm as f32 / 100.0,
        );
        let walked_pos = Position::new(
            core_bounds.min().x_cm + 1_200,
            core_bounds.min().z_cm + 1_200,
        );
        let far_pos = Vec2::new(
            (core_bounds.max().x_cm - 800) as f32 / 100.0,
            (core_bounds.max().z_cm - 800) as f32 / 100.0,
        );
        let mut grid = DiscoveryGrid::for_bounds(core_bounds);
        grid.reveal_circle(walked_pos, DISCOVERY_RADIUS_CM);

        let rid = RegionId::new(2).unwrap();
        let view = DiscoveryView {
            epoch: 1,
            revision: 1,
            result: DiscoveryResult::Ready,
            reveal_radius_cm: DISCOVERY_RADIUS_CM as u16,
            cell_size_cm: DISCOVERY_CELL_CM as u16,
            wallet_balance: None,
            regions: vec![RegionDiscovery {
                region_id: rid.get() as u16,
                cols: grid.cols(),
                rows: grid.rows(),
                charted: false,
                visited_bits: grid.bits().to_vec(),
            }],
            offers: Vec::new(),
        };
        let fog = FogView::from_frame(rid, bounds, Some(&view));
        let walked_vec = Vec2::new(
            walked_pos.x_cm as f32 / 100.0,
            walked_pos.z_cm as f32 / 100.0,
        );
        assert!(fog.is_walked(walked_vec));
        assert!(!fog.is_walked(far_pos));
        assert!(!fog.is_surveyed(far_pos));
        let fog_sig = fog.signature();

        let mut charted_view = view;
        charted_view.regions[0].charted = true;
        let charted_fog = FogView::from_frame(rid, bounds, Some(&charted_view));
        assert!(charted_fog.is_surveyed(far_pos));
        assert!(!charted_fog.is_walked(far_pos));
        assert_ne!(fog_sig, charted_fog.signature());
    }

    // C022-I01 and C022-I03: the compositor preserves the same pixels for the same survey.
    #[test]
    fn compositor_matches_every_quad_and_bounds() {
        let size = UVec2::new(117, 99);
        let mut random = 0x2c40_ba7bu32;
        let base: Vec<u8> = (0..size.x as usize * size.y as usize * 4 + 3)
            .map(|_| {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (random >> 24) as u8
            })
            .collect();
        for charted in [false, true] {
            for mask in 0..16 {
                let fog = FogView {
                    region_id: 2,
                    origin_m: Vec2::new(-11.45, -9.15),
                    cell_m: 8.0,
                    cols: 2,
                    rows: 2,
                    charted,
                    bits: &[mask],
                };
                assert_reference(&base, size, Vec2::new(-14.2, -13.7), 5.0, &fog);
                assert_reference(&base, size, Vec2::new(-15.55, -13.25), 4.2, &fog);
            }
            for (cols, rows, bits) in [
                (0, 0, &[][..]),
                (3, 0, &[255][..]),
                (3, 2, &[][..]),
                (3, 6, &[0b1010_1010, 0b0011_1100][..]),
            ] {
                let fog = FogView {
                    region_id: 2,
                    origin_m: Vec2::new(-11.45, -9.15),
                    cell_m: 3.25,
                    cols,
                    rows,
                    charted,
                    bits,
                };
                for pixels_per_m in [5.0, 1.0, -3.75, f32::INFINITY, f32::NAN] {
                    assert_reference(&base, size, Vec2::new(-6.45, -3.3), pixels_per_m, &fog);
                }
                assert_reference(&base, size, Vec2::new(f32::NAN, 5.0), 5.0, &fog);
                assert_reference(&base, UVec2::new(0, 10), Vec2::ZERO, 5.0, &fog);
            }
        }
    }

    fn assert_reference(
        base: &[u8],
        size: UVec2,
        origin: Vec2,
        pixels_per_m: f32,
        fog: &FogView<'_>,
    ) {
        let mut expected = vec![11; base.len()];
        let mut actual = expected.clone();
        reference_composite(base, &mut expected, size, origin, pixels_per_m, fog);
        composite(base, &mut actual, size, origin, pixels_per_m, fog);
        assert_eq!(
            actual, expected,
            "origin={origin:?}, density={pixels_per_m}, charted={}",
            fog.charted
        );
    }

    fn reference_composite(
        base: &[u8],
        out: &mut [u8],
        size: UVec2,
        origin_m: Vec2,
        pixels_per_m: f32,
        fog: &FogView<'_>,
    ) {
        debug_assert_eq!(base.len(), out.len());
        let w = size.x as usize;
        let h = size.y as usize;
        let inv_ppm = 1.0 / pixels_per_m;
        let inv_cell = 1.0 / fog.cell_m;
        let has_grid = fog.cols > 0 && fog.rows > 0;

        for y in 0..h {
            let wy = origin_m.y + (y as f32 + 0.5) * inv_ppm;
            let gy = (wy - fog.origin_m.y) * inv_cell - 0.5;
            let r0 = gy.floor() as i32;
            let fy = (gy - r0 as f32).clamp(0.0, 1.0);
            for x in 0..w {
                let wx = origin_m.x + (x as f32 + 0.5) * inv_ppm;
                let gx = (wx - fog.origin_m.x) * inv_cell - 0.5;
                let c0 = gx.floor() as i32;
                let fx = (gx - c0 as f32).clamp(0.0, 1.0);

                let walk_blend = if has_grid {
                    let b00 = if fog.bit(c0, r0) { 1.0_f32 } else { 0.0 };
                    let b10 = if fog.bit(c0 + 1, r0) { 1.0_f32 } else { 0.0 };
                    let b01 = if fog.bit(c0, r0 + 1) { 1.0_f32 } else { 0.0 };
                    let b11 = if fog.bit(c0 + 1, r0 + 1) {
                        1.0_f32
                    } else {
                        0.0
                    };
                    let top = b00 + (b10 - b00) * fx;
                    let bot = b01 + (b11 - b01) * fx;
                    let v = top + (bot - top) * fy;
                    let t = ((v - 0.18) / 0.54).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                } else {
                    0.0
                };

                let i = (y * w + x) * 4;
                let br = base[i];
                let bg = base[i + 1];
                let bb = base[i + 2];

                if walk_blend >= 0.995 {
                    out[i] = br;
                    out[i + 1] = bg;
                    out[i + 2] = bb;
                    out[i + 3] = 255;
                    continue;
                }

                let (ur, ug, ub) = if fog.charted {
                    // Warm sepia/vellum charted style: terrain, roads and buildings stay legible
                    // while remaining visually distinct from walked live territory.
                    let luma =
                        0.299 * f32::from(br) + 0.587 * f32::from(bg) + 0.114 * f32::from(bb);
                    let hatch = if (x + y) % 14 == 0 { -6.0 } else { 0.0 };
                    let sr = (f32::from(br) * 0.42 + luma * 0.62 + 12.0 + hatch).clamp(0.0, 255.0);
                    let sg = (f32::from(bg) * 0.42 + luma * 0.54 + 6.0 + hatch).clamp(0.0, 255.0);
                    let sb = (f32::from(bb) * 0.38 + luma * 0.40 - 4.0 + hatch).clamp(0.0, 255.0);
                    (sr, sg, sb)
                } else {
                    // Match the atlas backing so unseen land reveals no rectangular tile outlines.
                    (22.0, 27.0, 24.0)
                };

                out[i] = (ur + (f32::from(br) - ur) * walk_blend) as u8;
                out[i + 1] = (ug + (f32::from(bg) - ug) * walk_blend) as u8;
                out[i + 2] = (ub + (f32::from(bb) - ub) * walk_blend) as u8;
                out[i + 3] = 255;
            }
        }
    }
}
