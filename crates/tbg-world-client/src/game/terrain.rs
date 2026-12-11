//! The splat-mapped terrain material (ADR-0025, docs/assets/TERRAIN-TEXTURES.md).
//!
//! Each proposal ships three images with four 1024 px layers stacked
//! vertically (grass, forest soil, dirt path, wet soil), plus two shared
//! bedrock and gravel layers. The three channels store color with height
//! in alpha, a tangent-space normal map, and AO/roughness. They become 2D
//! array textures with CPU-built mipmaps and an anisotropic repeat sampler,
//! shared by every ground chunk through one material. Without the files
//! the ground keeps its painted vertex colors.

use bevy::{
    asset::RenderAssetUsages,
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
        TextureViewDimension,
    },
    shader::ShaderRef,
};

pub(super) type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainLayers>;

const SHADER: &str = "shaders/terrain.wesl";
/// Shader define that compiles the ADR-0065 biome tint into a terrain pipeline.
const BIOME_TINT_DEF: &str = "TERRAIN_BIOME_TINT";
const LAYERS: u32 = 6;
// GLES selects TEXTURE_CUBE_MAP for six square layers before seeing the D2Array view.
// A spare layer keeps all six authored mip chains bit-identical across renderers.
const STORAGE_LAYERS: u32 = LAYERS + cfg!(target_arch = "wasm32") as u32;
/// Meters per repeat: grass, forest soil, dirt path, wet soil.
const TILING_M: Vec4 = Vec4::new(3.0, 3.5, 2.5, 3.0);
/// Height-blend depth, normal strength, macro tint strength and the height
/// factor of the blend score (the terrain manifest's `blend`).
const SETTINGS: Vec4 = Vec4::new(0.32, 0.78, 0.92, 0.63);
pub(super) const PROPOSALS: [&str; 3] = ["A", "B", "C"];

#[derive(Clone, Copy, Debug, ShaderType, Reflect)]
pub(super) struct TerrainParams {
    tiling: Vec4,
    settings: Vec4,
    /// Linear color of each surface layer's 1×1 mip (grass, forest soil, dirt path,
    /// wet soil; alpha unused). Read once here instead of sampled for every pixel.
    means: [Vec4; 4],
    /// ADR-0065: biome surface tint (linear RGB + blend factor in `w`; `w == 0` keeps Frontier untouched).
    biome_tint: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(TerrainKey)]
pub(super) struct TerrainLayers {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    albedo: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    normal: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(105)]
    orm: Handle<Image>,
    #[uniform(106)]
    params: TerrainParams,
}

/// Pipeline key of a terrain material: whether it carries a biome tint.
///
/// Only tinted materials compile the tint block, so untinted ground (the Frontier, Explorer
/// City) runs the same fragment as Origins 0.9.3. The runtime tint branch of 0.9.4 changed the
/// compiled shader, and an Intel Gen12 laptop whose GPU hung on 0.9.4.2 had drawn 0.9.3; on this
/// project's Intel iGPU, other small reorderings of this fragment hang the GPU with the same
/// i915 error code (C022-I01, docs/evidence/ORIGINS-INTEL-IGPU-CRASH-2026-12-08.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct TerrainKey {
    biome_tint: bool,
}

impl From<&TerrainLayers> for TerrainKey {
    fn from(layers: &TerrainLayers) -> Self {
        Self {
            biome_tint: layers.params.biome_tint.w > 0.0,
        }
    }
}

impl MaterialExtension for TerrainLayers {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment
                .shader_defs
                .extend(shader_defs(key.bind_group_data));
        }
        Ok(())
    }
}

/// The terrain's own fragment shader defines for a material key.
fn shader_defs(key: TerrainKey) -> Vec<bevy::shader::ShaderDefVal> {
    if key.biome_tint {
        vec![BIOME_TINT_DEF.into()]
    } else {
        Vec::new()
    }
}

/// The selected proposal and its material once its images are ready.
#[derive(Resource)]
pub(super) struct Terrain {
    pub proposal: usize,
    load_requested: bool,
    sources: Option<[[Handle<Image>; 2]; 3]>,
    pub material: Option<Handle<TerrainMaterial>>,
    /// ADR-0065: cached biome variants sharing the same GPU texture arrays (`[Frontier, Scorched, Sand, Frozen]`).
    pub biome_materials: [Option<Handle<TerrainMaterial>>; 4],
    /// Bumped when the material changes, so the ground can follow.
    pub generation: u32,
}

impl Terrain {
    pub fn new(proposal: usize) -> Self {
        Self {
            proposal: proposal.min(PROPOSALS.len() - 1),
            load_requested: false,
            sources: None,
            material: None,
            biome_materials: [None, None, None, None],
            generation: 0,
        }
    }

    pub fn material_for(
        &self,
        biome: tbg_world_core::content::RegionBiome,
    ) -> Option<&Handle<TerrainMaterial>> {
        let idx = match biome {
            tbg_world_core::content::RegionBiome::Frontier => 0,
            tbg_world_core::content::RegionBiome::Scorched => 1,
            tbg_world_core::content::RegionBiome::SandDesert => 2,
            tbg_world_core::content::RegionBiome::FrozenDesert => 3,
        };
        self.biome_materials[idx]
            .as_ref()
            .or(self.material.as_ref())
    }
}

/// Load the selected proposal; F6 cycles A, B and C for comparison.
pub(super) fn select(
    keys: Res<ButtonInput<KeyCode>>,
    server: Res<AssetServer>,
    mut terrain: ResMut<Terrain>,
) {
    if keys.just_pressed(KeyCode::F6) {
        terrain.proposal = (terrain.proposal + 1) % PROPOSALS.len();
        terrain.load_requested = false;
    }
    if !terrain.load_requested {
        let folder = PROPOSALS[terrain.proposal];
        terrain.sources = Some(["albedo_height", "normal", "orm"].map(|name| {
            [folder, "STONE"].map(|dir| {
                server
                    .load_builder()
                    .with_settings(|settings: &mut ImageLoaderSettings| {
                        settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
                    })
                    .load(format!("terrain/{dir}/{name}.png"))
            })
        }));
        terrain.load_requested = true;
    }
}

/// Build the arrays and the material when the three images have loaded.
pub(super) fn prepare(
    mut terrain: ResMut<Terrain>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    let Some(sources) = terrain.sources.as_ref() else {
        return;
    };
    if !sources
        .iter()
        .flatten()
        .all(|handle| images.contains(handle))
    {
        return;
    }
    let build = |index: usize, channel| {
        let [soil, stone] = &sources[index];
        layered(images.get(soil)?, images.get(stone)?, channel)
    };
    let arrays = [
        build(0, Channel::Srgb),
        build(1, Channel::Normal),
        build(2, Channel::Linear),
    ];
    // The material owns the completed GPU arrays. Drop the stacked PNG inputs.
    terrain.sources = None;
    let [Some(albedo), Some(normal), Some(orm)] = arrays else {
        warn!("terrain textures do not hold {LAYERS} square layers; keeping painted ground");
        return;
    };
    let means = layer_means(&albedo);
    let albedo_handle = images.add(albedo);
    let normal_handle = images.add(normal);
    let orm_handle = images.add(orm);
    let tints = [
        // Frontier: untouched lush splat.
        Vec4::new(1.0, 1.0, 1.0, 0.0),
        // Scorched Badlands: charred basalt ash & warm burnt earth.
        Vec4::new(0.085, 0.068, 0.058, 0.92),
        // Sand Desert: golden sunlit dunes & ochre sandstone.
        Vec4::new(0.56, 0.38, 0.14, 0.92),
        // Frozen Desert: glacial snow & arctic frost-slate.
        Vec4::new(0.68, 0.78, 0.88, 0.92),
    ];
    for (slot, biome_tint) in terrain.biome_materials.iter_mut().zip(tints) {
        let extension = TerrainLayers {
            albedo: albedo_handle.clone(),
            normal: normal_handle.clone(),
            orm: orm_handle.clone(),
            params: TerrainParams {
                tiling: TILING_M,
                settings: SETTINGS,
                means,
                biome_tint,
            },
        };
        *slot = Some(materials.add(ExtendedMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.9,
                reflectance: 0.2,
                ..default()
            },
            extension,
        }));
    }
    terrain.material = terrain.biome_materials[0].clone();
    terrain.generation = terrain.generation.wrapping_add(1);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Channel {
    Srgb,
    Normal,
    Linear,
}

/// Reinterpret vertically stacked layers as a 2D array with a full mip chain.
fn layered(source: &Image, stone: &Image, channel: Channel) -> Option<Image> {
    let width = source.width();
    let height = source.height();
    if height != width * 4
        || stone.width() != width
        || stone.height() != width * 2
        || !width.is_power_of_two()
    {
        return None;
    }
    let mut rgba = to_rgba8(source)?;
    rgba.extend(to_rgba8(stone)?);
    let levels = width.trailing_zeros() + 1;
    let layer_bytes = (width * width * 4) as usize;
    let mip_bytes: usize = (0..levels)
        .map(|mip| ((width >> mip) as usize).pow(2) * 4)
        .sum();
    let storage_bytes = mip_bytes * STORAGE_LAYERS as usize;
    let mut data = Vec::with_capacity(storage_bytes);
    for layer in 0..LAYERS as usize {
        let mut level = rgba[layer * layer_bytes..(layer + 1) * layer_bytes].to_vec();
        let mut size = width;
        data.extend_from_slice(&level);
        while size > 1 {
            level = downsample(&level, size, channel);
            size /= 2;
            data.extend_from_slice(&level);
        }
    }
    data.resize(storage_bytes, 0);
    let format = if channel == Channel::Srgb {
        TextureFormat::Rgba8UnormSrgb
    } else {
        TextureFormat::Rgba8Unorm
    };
    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height: width,
            depth_or_array_layers: STORAGE_LAYERS,
        },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.label = Some(match channel {
        Channel::Srgb => "Origins terrain albedo",
        Channel::Normal => "Origins terrain normal",
        Channel::Linear => "Origins terrain ORM",
    });
    image.texture_descriptor.mip_level_count = levels;
    image.data_order = TextureDataOrder::LayerMajor;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    Some(image)
}

/// The linear color of each surface layer's last (1×1) mip. The fragment shader used
/// to sample that one texel on every pixel; as a uniform it costs the integrated GPU
/// about 0.9 ms less per frame. This decode is exact, while the sampler returned the
/// texel at its own filtering precision, so a pixel may differ by one 8-bit level.
fn layer_means(albedo: &Image) -> [Vec4; 4] {
    let data = albedo.data.as_deref().unwrap_or_default();
    let layer_bytes = data.len() / STORAGE_LAYERS as usize;
    std::array::from_fn(|layer| {
        let end = (layer + 1) * layer_bytes;
        match data.get(end.saturating_sub(4)..end) {
            Some(&[r, g, b, _]) => Vec4::new(decode_srgb(r), decode_srgb(g), decode_srgb(b), 1.0),
            _ => Vec4::ONE,
        }
    })
}

/// The correctly rounded linear value of one 8-bit sRGB channel.
fn decode_srgb(value: u8) -> f32 {
    let encoded = f64::from(value) / 255.0;
    let linear = if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    };
    linear as f32
}

fn to_rgba8(image: &Image) -> Option<Vec<u8>> {
    let data = image.data.as_ref()?;
    match image.texture_descriptor.format {
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb => Some(data.clone()),
        _ => {
            let converted = image.convert(TextureFormat::Rgba8Unorm)?;
            converted.data
        }
    }
}

/// A 2x2 box filter; color averages in linear light, normals renormalize.
/// Build a contiguous linear-light mip chain once for a loaded standalone titan paint atlas.
pub(super) fn paint_mips(image: &mut Image) -> bool {
    let width = image.width();
    if width != image.height() || !width.is_power_of_two() || width > 2048 {
        return false;
    }
    let Some(mut level) = to_rgba8(image) else {
        return false;
    };
    let mut data = level.clone();
    let mut size = width;
    while size > 1 {
        level = downsample(&level, size, Channel::Srgb);
        size /= 2;
        data.extend_from_slice(&level);
    }
    image.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    image.texture_descriptor.mip_level_count = width.trailing_zeros() + 1;
    image.texture_descriptor.label = Some("Origins glTF albedo");
    image.data = Some(data);
    image.sampler = ImageSampler::linear();
    true
}

fn downsample(level: &[u8], size: u32, channel: Channel) -> Vec<u8> {
    match channel {
        Channel::Srgb => downsample_channel::<true, false>(level, size),
        Channel::Normal => downsample_channel::<false, true>(level, size),
        Channel::Linear => downsample_channel::<false, false>(level, size),
    }
}

fn downsample_channel<const SRGB: bool, const NORMAL: bool>(level: &[u8], size: u32) -> Vec<u8> {
    let half = (size / 2) as usize;
    let size = size as usize;
    let mut out = Vec::with_capacity(half * half * 4);
    // Decode each possible sRGB byte once with the same conversion as the filter.
    let linear: [f32; 256] = if SRGB {
        std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0))
    } else {
        [0.0; 256]
    };
    for y in 0..half {
        for x in 0..half {
            let mut sum = [0.0_f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = ((y * 2 + dy) * size + x * 2 + dx) * 4;
                for c in 0..4 {
                    let value = level[at + c];
                    sum[c] += if SRGB && c < 3 {
                        linear[usize::from(value)]
                    } else {
                        f32::from(value) / 255.0
                    };
                }
            }
            let mut texel = sum.map(|value| value / 4.0);
            if NORMAL {
                let n = Vec3::new(texel[0], texel[1], texel[2]) * 2.0 - 1.0;
                let n = n.normalize_or(Vec3::Z) * 0.5 + 0.5;
                texel = [n.x, n.y, n.z, texel[3]];
            }
            for (c, value) in texel.iter().enumerate() {
                let value = if SRGB && c < 3 {
                    linear_to_srgb(*value)
                } else {
                    *value
                };
                out.push((value.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
    }
    out
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> f32 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::shader::ShaderDefVal;

    fn layers_tinted(blend: f32) -> TerrainLayers {
        TerrainLayers {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
            params: TerrainParams {
                tiling: TILING_M,
                settings: SETTINGS,
                means: [Vec4::ZERO; 4],
                biome_tint: Vec4::new(0.56, 0.38, 0.14, blend),
            },
        }
    }

    #[test]
    fn c022_i01_only_tinted_ground_compiles_the_biome_tint() {
        // The Frontier and Explorer City keep the Origins 0.9.3 fragment: no tint define.
        assert!(shader_defs(TerrainKey::from(&layers_tinted(0.0))).is_empty());
        assert_eq!(
            shader_defs(TerrainKey::from(&layers_tinted(0.92))),
            vec![ShaderDefVal::from(BIOME_TINT_DEF)]
        );
    }

    #[test]
    fn c022_i01_the_tint_code_lives_only_under_its_define() {
        let source = include_str!("../../../../assets/shaders/terrain.wesl");
        let open = format!("@if({BIOME_TINT_DEF}) {{\n");
        let start = source.find(&open).expect("tint block") + open.len();
        let block = &source[start..start + source[start..].find("\n}\n").expect("block end")];
        // Outside the block the shader only declares the uniform field, which compiles to no code.
        let uses = |text: &str| text.matches("terrain.biome_tint").count();
        assert_eq!(uses(source), uses(block));
        assert!(uses(block) > 0);
    }

    #[test]
    fn stacked_layers_become_an_array_with_a_full_mip_chain() {
        let width = 8;
        let source = |layers| {
            Image::new(
                Extent3d {
                    width,
                    height: width * layers,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                vec![128; (width * width * layers * 4) as usize],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            )
        };
        let array = layered(&source(4), &source(2), Channel::Srgb).unwrap();
        assert_eq!(
            array.texture_descriptor.size.depth_or_array_layers,
            STORAGE_LAYERS
        );
        assert_eq!(array.texture_descriptor.mip_level_count, 4);
        // 8x8 + 4x4 + 2x2 + 1x1 texels per layer.
        let per_layer = (64 + 16 + 4 + 1) * 4;
        let data = array.data.unwrap();
        assert_eq!(data.len(), per_layer * STORAGE_LAYERS as usize);
        assert!(data[per_layer * LAYERS as usize..].iter().all(|&v| v == 0));
    }

    #[test]
    fn c022_i01_srgb_mips_keep_the_height_channel_linear() {
        let pixels = [
            0, 32, 255, 16, 255, 48, 16, 32, 128, 64, 128, 192, 64, 96, 32, 255,
        ];
        assert_eq!(downsample(&pixels, 2, Channel::Srgb), [153, 65, 151, 124]);
    }

    #[test]
    fn layer_means_hold_each_surface_layers_last_mip() {
        let width = 8;
        // Every stacked layer is one flat color, so its 1×1 mip keeps that color.
        let stacked = |layers: u32, first: u8| {
            let data = (0..layers)
                .flat_map(|layer| {
                    let value = first + layer as u8 * 40;
                    std::iter::repeat_n([value, value / 2, 255 - value, 255], 64).flatten()
                })
                .collect();
            Image::new(
                Extent3d {
                    width,
                    height: width * layers,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                data,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            )
        };
        let array = layered(&stacked(4, 20), &stacked(2, 200), Channel::Srgb).unwrap();
        for (layer, mean) in layer_means(&array).into_iter().enumerate() {
            let value = 20 + layer as u8 * 40;
            let decoded = [value, value / 2, 255 - value].map(decode_srgb);
            assert_eq!(mean, Vec4::new(decoded[0], decoded[1], decoded[2], 1.0));
        }
    }
}
