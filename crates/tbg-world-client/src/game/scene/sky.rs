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
    const EDGE: u32 = 192;
    let mut data = Vec::with_capacity((EDGE * EDGE * 6 * 4) as usize);
    for face in 0..6 {
        for y in 0..EDGE {
            for x in 0..EDGE {
                let u = (x as f32 + 0.5) * (2.0 / EDGE as f32) - 1.0;
                let v = (y as f32 + 0.5) * (2.0 / EDGE as f32) - 1.0;
                let direction = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                };
                let rgb = sky_color(direction.normalize()).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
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

fn sky_color(ray: Vec3) -> Vec3 {
    let height = ray.y;
    let azimuth = ray.xz().normalize_or_zero();
    let sunlight = azimuth.dot(Vec2::new(-0.70, 0.714)).max(0.0).powi(3);
    let horizon = Vec3::new(0.77, 0.83, 0.80).lerp(Vec3::new(1.0, 0.83, 0.64), sunlight);
    let mut color = horizon.lerp(Vec3::new(0.32, 0.55, 0.73), height.max(0.0).sqrt());
    if height > 0.02 {
        let projected = ray.xz() / (height + 0.23);
        let masses = fractal(projected * Vec2::new(1.0, 2.6) + 6.0);
        let cloud = ((masses - 0.49) * 3.5).clamp(0.0, 0.75) * ((height - 0.02) * 5.0).min(1.0);
        color = color.lerp(Vec3::new(0.98, 0.92, 0.82), cloud);
    }
    let solar = ray.dot(Vec3::new(-0.48, 0.73, 0.49).normalize()).max(0.0);
    color = color.lerp(Vec3::new(1.0, 0.83, 0.61), solar.powi(19) * 0.26);
    color = color.lerp(
        Vec3::new(1.0, 0.97, 0.83),
        ((solar - 0.9985) / 0.0012).clamp(0.0, 1.0),
    );
    let far = 0.065 + fractal(azimuth * 5.0) * 0.105 + noise(azimuth * 39.0) * 0.008;
    let near = 0.015 + fractal(azimuth * 6.0 + 31.0) * 0.10 + noise(azimuth * 26.0) * 0.006;
    for (ridge, tint) in [
        (far, Vec3::new(0.57, 0.68, 0.70)),
        (near, Vec3::new(0.43, 0.58, 0.58)),
    ] {
        let cover = ((ridge - height) * 115.0).clamp(0.0, 1.0);
        color = color.lerp(tint.lerp(horizon, sunlight * 0.22), cover);
    }
    color
}
