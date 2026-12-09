//! The cinematic sky dome (ENV04, ENV05): a camera-centred sphere drawn by `sky.wesl`.
//!
//! The dome replaces the old baked cubemap. Its gradient, haze, cloud colours and distant
//! ridgelines come from the region's [`super::atmosphere`] profile. The sun disk and directional
//! light use the same celestial direction. Clouds are two layers sampled from one
//! small tiling noise texture baked here (no ray marching): broken cumulus masses with sunlit
//! tops and shaded bases, and thin high streaks. The quality tier decides whether they drift
//! and how many samples shade them.

mod lunar_surface;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

pub(crate) type Sky = ExtendedMaterial<StandardMaterial, SkyDome>;

/// Inside the camera's far plane (155 m) and beyond the farthest regional fog end, so
/// geometry the dome hides has already dissolved into haze of the same colour.
pub(super) const DOME_RADIUS_M: f32 = 150.0;
const NOISE_EDGE: u32 = 256;
/// Number of `vec4` parameters in the dome's uniform.
pub(super) const PARAMS: usize = 20;

#[derive(Asset, Reflect, AsBindGroup, Clone, Debug)]
pub(crate) struct SkyDome {
    /// 0 zenith rgb + brightness, 1 horizon rgb + sun-side warmth, 2 haze rgb + low mist,
    /// 3 cloud lit rgb + cover, 4 cloud shade rgb + softness, 5 cirrus opacity, quality and
    /// scale, 6 silhouette tier heights (m: far, mid, near) + feature frequency,
    /// 7 silhouette tint rgb + silhouette mist, 8 solar direction + daylight,
    /// 9 lunar direction + horizon visibility, 10–11 independently wrapped cloud offsets,
    /// 12 solar rgb + direct strength, 13 lunar right tangent + illuminated fraction,
    /// 14 family weights (hills, dunes, mesas, peaks), 15 family weights (cones, canopy,
    /// forts) + ash plume, 16 eye x, z from the region centre, eye height, hash salt,
    /// 17 tier ring radii (m) + snowline, 18 accent rgb + gap depth, 19 two gap bearings and
    /// half-widths (ADR-0068).
    #[uniform(100)]
    pub(crate) params: [Vec4; PARAMS],
    #[texture(101)]
    #[sampler(102)]
    pub(crate) noise: Handle<Image>,
}

impl MaterialExtension for SkyDome {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }
}

/// Spawn the dome as a child of the world camera so it always surrounds the eye.
pub(super) fn spawn(
    commands: &mut Commands,
    camera: Entity,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    materials: &mut Assets<Sky>,
) -> Handle<Sky> {
    let material = materials.add(Sky {
        base: StandardMaterial {
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        },
        extension: SkyDome {
            params: [Vec4::ZERO; PARAMS],
            noise: images.add(noise_texture()),
        },
    });
    commands.spawn((
        Name::new("Sky dome"),
        Mesh3d(meshes.add(Sphere::new(DOME_RADIUS_M).mesh().uv(48, 24))),
        MeshMaterial3d(material.clone()),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        NoFrustumCulling,
        ChildOf(camera),
    ));
    material
}

/// One mip-mapped texture serves both the clouds and the Moon's albedo.
/// RGB is seamless noise, while the disk occupies a padded region of alpha.
fn noise_texture() -> Image {
    let mut data = Vec::new();
    let mut level: Vec<[f32; 4]> = (0..NOISE_EDGE * NOISE_EDGE)
        .map(|i| {
            let s = (i % NOISE_EDGE) as f32 / NOISE_EDGE as f32;
            let t = (i / NOISE_EDGE) as f32 / NOISE_EDGE as f32;
            let broad = stretch(fbm(s, t, 4, 5, 11));
            let grain = stretch(fbm(s, t, 16, 4, 37));
            [
                broad,
                stretch(fbm(s, t, 8, 5, 23)),
                grain,
                lunar_surface::albedo(s, t, broad, grain),
            ]
        })
        .collect();
    let mut edge = NOISE_EDGE;
    let mut levels = 0;
    loop {
        for texel in &level {
            data.extend(texel.map(|channel| (channel * 255.0).round() as u8));
        }
        levels += 1;
        if edge == 1 {
            break;
        }
        level = halve(&level, edge);
        edge /= 2;
    }
    let mut image = Image::new(
        Extent3d {
            width: NOISE_EDGE,
            height: NOISE_EDGE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; (NOISE_EDGE * NOISE_EDGE * 4) as usize],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// Box-filter one mip level down, wrapping at the edges like the sampler.
fn halve(level: &[[f32; 4]], edge: u32) -> Vec<[f32; 4]> {
    let half = edge / 2;
    let at = |x: u32, y: u32| level[((y % edge) * edge + (x % edge)) as usize];
    (0..half * half)
        .map(|i| {
            let (x, y) = ((i % half) * 2, (i / half) * 2);
            let quad = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            std::array::from_fn(|c| quad.iter().map(|t| t[c]).sum::<f32>() * 0.25)
        })
        .collect()
}

/// Spread the narrow fbm distribution over the full byte range.
fn stretch(value: f32) -> f32 {
    ((value - 0.5) * 2.1 + 0.5).clamp(0.0, 1.0)
}

/// Periodic fractal value noise over the unit square; `base` lattice cells per tile.
fn fbm(s: f32, t: f32, base: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut norm, mut amplitude, mut period) = (0.0, 0.0, 0.5, base);
    for octave in 0..octaves {
        sum += amplitude
            * value(
                s * period as f32,
                t * period as f32,
                period,
                seed.wrapping_add(octave),
            );
        norm += amplitude;
        amplitude *= 0.5;
        period *= 2;
    }
    sum / norm
}

fn value(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let (x, y) = (u.floor() as i32, v.floor() as i32);
    let (fx, fy) = (u - x as f32, v - y as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let corner = |dx: i32, dy: i32| lattice(x + dx, y + dy, period, seed);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx;
    top + (bottom - top) * sy
}

fn lattice(x: i32, y: i32, period: i32, seed: u32) -> f32 {
    let (x, y) = (x.rem_euclid(period) as u32, y.rem_euclid(period) as u32);
    let mut hash =
        x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0x5bd1_e995);
    hash ^= hash >> 15;
    (hash & 0xffff) as f32 / 65_535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloud_noise_tiles_seamlessly() {
        // Opposite edges of the tile meet without a seam, so drifting clouds never show one.
        for t in [0.0, 0.31, 0.77] {
            let left = fbm(0.0, t, 4, 5, 11);
            let right = fbm(1.0 - 1e-6, t, 4, 5, 11);
            assert!((left - right).abs() < 0.01, "{left} {right}");
        }
    }
}
