//! Small prefiltered hemisphere maps provide a blue skylight rim and a warm ground bounce.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::EnvironmentMapLight,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
        TextureViewDimension,
    },
};

pub(super) fn environment(images: &mut Assets<Image>) -> EnvironmentMapLight {
    EnvironmentMapLight {
        diffuse_map: images.add(cube(8, true)),
        specular_map: images.add(cube(32, false)),
        intensity: 390.0,
        ..default()
    }
}

fn cube(edge: u32, diffuse: bool) -> Image {
    let levels = if diffuse { 1 } else { edge.ilog2() + 1 };
    let mut pixels = Vec::new();
    for face in 0..6 {
        for level in 0..levels {
            let size = edge >> level;
            let rough = if diffuse {
                1.0
            } else {
                level as f32 / (levels - 1) as f32
            };
            for y in 0..size {
                for x in 0..size {
                    let u = (x as f32 + 0.5) * (2.0 / size as f32) - 1.0;
                    let v = (y as f32 + 0.5) * (2.0 / size as f32) - 1.0;
                    let mut ray = direction(face, u, v);
                    ray.z = -ray.z;
                    let h = (ray.y / (0.12 + rough * 0.86) + 0.5).clamp(0.0, 1.0);
                    let t = h * h * (3.0 - 2.0 * h);
                    let sky = Vec3::new(0.50, 0.68, 0.86);
                    let ground = Vec3::new(0.32, 0.34, 0.22);
                    let sun = ray.dot(Vec3::new(-0.48, 0.73, 0.49)).max(0.0);
                    let light = ground.lerp(sky, t)
                        + Vec3::new(0.42, 0.29, 0.12)
                            * sun.powf(4.5 + (1.0 - rough) * 85.0)
                            * (1.0 - 0.70 * rough);
                    let rgb = light.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
                    pixels.extend_from_slice(&[rgb.x as u8, rgb.y as u8, rgb.z as u8, 255]);
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: edge,
            height: edge,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        vec![0; (edge * edge * 6 * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(pixels);
    image.data_order = TextureDataOrder::LayerMajor;
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    image
}

/// The world direction of a cubemap texel (face order +x, -x, +y, -y, +z, -z).
fn direction(face: u32, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}
