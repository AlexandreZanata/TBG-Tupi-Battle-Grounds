//! Living biomes and infinite horizons (ADR-0068): declarative landscape profiles, the one
//! ground height function, the decorative skirt and far clusters beyond the bounds, and the
//! sky dome's distant silhouettes.
//!
//! Layers: NEAR is the dressed walkable region (`world_layout`), MID is the skirt mesh and the
//! merged far clusters out to the fog, FAR is drawn by `sky.wesl` from [`horizon`]. Everything
//! here is presentation: the authority stays two-dimensional and never reads a height.

mod exterior;
pub(in crate::game) mod far;
mod far_kinds;
mod far_shapes;
pub(in crate::game) mod horizon;
mod lattice;
pub(in crate::game) mod profile;
mod relief;
pub(in crate::game) mod skirt;
mod validation;

#[cfg(not(target_arch = "wasm32"))]
pub(in crate::game) mod capture;
#[cfg(test)]
mod tests;

pub(in crate::game) use profile::{Preset, resolve};
pub(in crate::game) use relief::{Flat, Relief, Site};
pub(in crate::game) use validation::{MAX_RELIEF_M, MAX_SLOPE_DEG};
