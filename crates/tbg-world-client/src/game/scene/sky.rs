//! A seamless static dawn sky with cloud wisps and layered river-basin ridgelines.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::Skybox,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};

use crate::scenery::ground::{fractal, noise};

/// Bake the view-independent atmosphere once; rendering costs one cubemap lookup.
pub(super) fn dawn(images: &mut Assets<Image>) -> Skybox {
    const EDGE: u32 = 384;
    let mut data = Vec::with_capacity((EDGE * EDGE * 6 * 4) as usize);
    for face in 0..6 {
        for y in 0..EDGE {
            for x in 0..EDGE {
                let u = (x as f32 + 0.5) * (2.0 / EDGE as f32) - 1.0;
                let v = (y as f32 + 0.5) * (2.0 / EDGE as f32) - 1.0;
                let rgb = sky_color(direction(face, u, v)).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
                data.extend_from_slice(&[rgb.x as u8, rgb.y as u8, rgb.z as u8, 255]);
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: EDGE,
            height: EDGE,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.sampler = ImageSampler::linear();
    Skybox {
        image: Some(images.add(image)),
        brightness: 1250.0,
        ..default()
    }
}

pub(super) fn direction(face: u32, u: f32, v: f32) -> Vec3 {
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

fn sky_color(ray: Vec3) -> Vec3 {
    let height = ray.y;
    let azimuth = ray.xz().normalize_or_zero();
    let sunlight = azimuth.dot(Vec2::new(-0.70, 0.714)).max(0.0).powi(3);
    let horizon = Vec3::new(0.75, 0.84, 0.82).lerp(Vec3::new(1.0, 0.86, 0.67), sunlight);
    let mut color = horizon.lerp(Vec3::new(0.24, 0.50, 0.74), height.max(0.0).powf(0.55));
    if height > 0.02 {
        let projected = ray.xz() / (height + 0.22);
        let masses = fractal(projected * Vec2::new(1.0, 2.3) + 6.0);
        let wisps = fractal(projected * Vec2::new(2.8, 4.4) + 19.3);
        let cloud_density = masses * 0.72 + wisps * 0.28;
        let cloud =
            ((cloud_density - 0.48) * 3.8).clamp(0.0, 0.82) * ((height - 0.02) * 5.0).min(1.0);
        // Sunlit warm cream cloud tops with soft cool-azure shaded bases!
        let cloud_shade = Vec3::new(0.76, 0.82, 0.87).lerp(
            Vec3::new(1.0, 0.95, 0.86),
            ((wisps - 0.32) * 2.2).clamp(0.0, 1.0),
        );
        color = color.lerp(cloud_shade, cloud);
    }
    let solar = ray.dot(Vec3::new(-0.48, 0.73, 0.49).normalize()).max(0.0);
    color = color.lerp(Vec3::new(1.0, 0.85, 0.63), solar.powi(16) * 0.30);
    color = color.lerp(
        Vec3::new(1.0, 0.98, 0.85),
        ((solar - 0.9982) / 0.0014).clamp(0.0, 1.0),
    );
    if height < 0.25 {
        color = river_ranges(azimuth, height, sunlight, horizon, color);
    }
    color
}

/// Bake the tepui, cloud forest and near treeline into the horizon once.
fn river_ranges(azimuth: Vec2, height: f32, sunlight: f32, horizon: Vec3, sky: Vec3) -> Vec3 {
    let mut color = sky;
    // Three misty South American horizon tiers (tepui mesas, cloud-forest ridges,
    // soft misty jungle treeline) fading smoothly into warm-teal valley haze near horizon.
    let tepui_raw = fractal(azimuth * 4.2 + 9.0);
    let tepui = 0.088 + (tepui_raw * 2.4).clamp(0.0, 0.95) * 0.105 + noise(azimuth * 36.0) * 0.005;
    let mid = 0.052 + fractal(azimuth * 6.5 + 21.0) * 0.092 + noise(azimuth * 42.0) * 0.007;
    let near = 0.020 + fractal(azimuth * 10.5 + 47.0) * 0.055 + noise(azimuth * 64.0) * 0.011;
    let valley_mist = Vec3::new(0.60, 0.72, 0.72);
    for (ridge, tint, mist_bias) in [
        (tepui, Vec3::new(0.57, 0.69, 0.72), 0.30),
        (mid, Vec3::new(0.45, 0.59, 0.60), 0.25),
        (near, Vec3::new(0.37, 0.52, 0.48), 0.42),
    ] {
        let cover = ((ridge - height) * 95.0).clamp(0.0, 1.0);
        let low_haze = (1.0 - ((height + 0.02) / 0.09).clamp(0.0, 1.0)) * mist_bias;
        let layer_col = tint
            .lerp(horizon, sunlight * 0.22)
            .lerp(valley_mist, low_haze);
        color = color.lerp(layer_col, cover);
    }
    color
}
