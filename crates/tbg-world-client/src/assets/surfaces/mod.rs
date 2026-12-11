//! Install baked semantic mip tails on the original GLB image handles during asset loading.

#[cfg(not(target_family = "wasm"))]
mod exact_reuse;
mod quality;

use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

use bevy::{
    asset::LoadContext,
    gltf::{
        GltfAssetLabel,
        extensions::{ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers},
        gltf,
    },
    image::{CompressedImageFormats, ImageSampler, ImageType},
    mesh::MeshVertexAttribute,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::TextureFormat,
    tasks::ConditionalSendFuture,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Pack {
    file: String,
    textures: Vec<Surface>,
}

#[derive(Deserialize)]
struct Surface {
    index: usize,
    role: Role,
    width: u32,
    height: u32,
    stamp: u32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    Albedo,
    Cutout,
    Emissive,
    Normal,
    Orm,
    Occlusion,
}

impl Role {
    fn label(self) -> &'static str {
        match self {
            Self::Albedo => "Origins glTF albedo",
            Self::Cutout => "Origins glTF alpha-tested albedo",
            Self::Emissive => "Origins glTF emissive",
            Self::Normal => "Origins glTF normal",
            Self::Orm => "Origins glTF ORM",
            Self::Occlusion => "Origins glTF occlusion",
        }
    }

    fn format(self) -> TextureFormat {
        match self {
            Self::Albedo | Self::Cutout | Self::Emissive => TextureFormat::Rgba8UnormSrgb,
            _ => TextureFormat::Rgba8Unorm,
        }
    }
}

type PackIndex = BTreeMap<String, Pack>;

pub(super) fn install(app: &mut App) {
    let Some(handlers) = app.world().get_resource::<GltfExtensionHandlers>() else {
        return;
    };
    let handlers = handlers.0.clone();
    let quality = quality::install(app);
    let hook = Hook {
        processed: false,
        index: Arc::default(),
        quality,
        #[cfg(not(target_family = "wasm"))]
        exact_reuse: exact_reuse::SurfaceImages::from_app(app),
    };
    #[cfg(target_family = "wasm")]
    bevy::tasks::block_on(async { handlers.write().await.push(Box::new(hook)) });
    #[cfg(not(target_family = "wasm"))]
    handlers.write_blocking().push(Box::new(hook));
}

#[derive(Clone)]
struct Hook {
    processed: bool,
    index: Arc<OnceLock<PackIndex>>,
    quality: quality::FilterQuality,
    #[cfg(not(target_family = "wasm"))]
    exact_reuse: Option<Arc<exact_reuse::SurfaceImages>>,
}

impl GltfExtensionHandler for Hook {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_gltf_primitive(
        &mut self,
        ctx: &mut LoadContext<'_>,
        gltf: &gltf::Gltf,
        _: &gltf::Mesh,
        _: &gltf::Primitive,
        buffers: &[Vec<u8>],
        _: &HashMap<Box<str>, MeshVertexAttribute>,
        _: bool,
        _: bool,
        _: &mut Option<Mesh>,
    ) -> impl ConditionalSendFuture<Output = ()> {
        async move {
            if std::mem::replace(&mut self.processed, true) || gltf.textures().len() == 0 {
                return;
            }
            let model = ctx.path().path().to_string_lossy().replace('\\', "/");
            let Some(pack) = self.pack(ctx, &model).await else {
                return;
            };
            if let Err(error) = self.prepare(ctx, gltf, buffers, pack).await {
                warn!("World mip chain unavailable for {model}: {error}");
                return;
            }
            #[cfg(not(target_family = "wasm"))]
            if let Some(exact_reuse) = &self.exact_reuse {
                exact_reuse.share(ctx, gltf, &model, pack);
            }
        }
    }
}

impl Hook {
    async fn pack(&self, ctx: &mut LoadContext<'_>, model: &str) -> Option<&Pack> {
        // Keep this index with the asset root. An art-only update can replace a GLB and its
        // bake without rebuilding the client; parallel initial loads converge on one index.
        if self.index.get().is_none() {
            let result = match ctx.read_asset_bytes("world_mips/index.json").await {
                Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            match result {
                Ok(index) => {
                    let _ = self.index.set(index);
                }
                Err(error) => {
                    if self.index.set(PackIndex::default()).is_ok() {
                        warn!("World mip index unavailable: {error}");
                    }
                }
            }
        }
        self.index.get()?.get(model)
    }

    async fn prepare(
        &self,
        ctx: &mut LoadContext<'_>,
        gltf: &gltf::Gltf,
        buffers: &[Vec<u8>],
        pack: &Pack,
    ) -> Result<(), String> {
        let expected = pack.validate(ctx, gltf, buffers)?;
        // The PNG is a lossless transport for the concatenated smaller levels. It is decoded
        // on the asset task, never registered as another texture and never uploaded to the GPU.
        let bytes = ctx
            .read_asset_bytes(format!("world_mips/{}", pack.file))
            .await
            .map_err(|e| e.to_string())?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.get(12..16) != Some(b"IHDR")
            || bytes.get(16..20) != Some(&expected.0.to_be_bytes())
            || bytes.get(20..24) != Some(&expected.1.to_be_bytes())
        {
            return Err("invalid packed mip dimensions".into());
        }
        let atlas = Image::from_buffer(
            &bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            false,
            ImageSampler::Default,
            Default::default(),
        )
        .map_err(|e| e.to_string())?;
        drop(bytes);
        let pixels = atlas.data.as_deref().ok_or("missing world mip pixels")?;
        let mut offset = 0;
        for row in &pack.textures {
            let label = GltfAssetLabel::Texture(row.index).to_string();
            let source = ctx
                .get_labeled(&label)
                .and_then(|a| a.get::<Image>())
                .ok_or("missing embedded image")?;
            let base = source.data.as_deref().ok_or("missing base pixels")?;
            let end = offset + row.tail_bytes();
            let mut data = Vec::with_capacity(base.len() + end - offset);
            data.extend_from_slice(base);
            data.extend_from_slice(pixels.get(offset..end).ok_or("truncated mip pixels")?);
            let mut image = Image {
                data: Some(data),
                data_order: source.data_order,
                texture_descriptor: source.texture_descriptor.clone(),
                texture_view_descriptor: source.texture_view_descriptor.clone(),
                sampler: source.sampler.clone(),
                // Retain the sampler metadata in the main world; release staging pixels
                // after upload. Quality changes only need a new GPU sampler.
                asset_usage: bevy::asset::RenderAssetUsages::RENDER_WORLD,
                copy_on_resize: source.copy_on_resize,
            };
            image.texture_descriptor.mip_level_count = row.levels();
            image.texture_descriptor.label = Some(row.role.label());
            image
                .sampler
                .get_or_init_descriptor()
                .set_anisotropic_filter(self.quality.clamp());
            let _ = ctx.add_labeled_asset(label, image);
            offset = end;
        }
        Ok(())
    }
}

impl Pack {
    fn validate(
        &self,
        ctx: &LoadContext<'_>,
        gltf: &gltf::Gltf,
        buffers: &[Vec<u8>],
    ) -> Result<(u32, u32), String> {
        let hash = self
            .file
            .strip_suffix(".png")
            .ok_or("invalid mip pack name")?;
        if hash.len() != 24 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid mip pack name".into());
        }
        let mut bytes = 0usize;
        let mut width = 1;
        for row in &self.textures {
            if source_stamp(gltf, buffers, row.index) != Some(row.stamp) {
                return Err(format!(
                    "texture {} source changed; rebake the mip pack",
                    row.index
                ));
            }
            let label = GltfAssetLabel::Texture(row.index).to_string();
            let image = ctx
                .get_labeled(&label)
                .and_then(|a| a.get::<Image>())
                .ok_or("missing embedded image")?;
            let base_bytes = (row.width as usize)
                .checked_mul(row.height as usize)
                .and_then(|n| n.checked_mul(4))
                .filter(|&n| n > 0)
                .ok_or("invalid base image size")?;
            if image.texture_descriptor.format != row.role.format()
                || (image.width(), image.height()) != (row.width, row.height)
                || image.data.as_ref().map(Vec::len) != Some(base_bytes)
            {
                return Err(format!("unexpected format or dimensions for {label}"));
            }
            bytes = bytes
                .checked_add(row.tail_bytes())
                .ok_or("invalid mip pack length")?;
            width = width.max(row.width / 2);
        }
        let height = (bytes / 4)
            .div_ceil(width as usize)
            .try_into()
            .map_err(|_| "invalid mip pack height")?;
        Ok((width, height))
    }
}

impl Surface {
    fn levels(&self) -> u32 {
        self.width.max(self.height).ilog2() + 1
    }
    fn tail_bytes(&self) -> usize {
        (1..self.levels())
            .map(|level| {
                (self.width >> level).max(1) as usize * (self.height >> level).max(1) as usize * 4
            })
            .sum()
    }
}

/// Check the embedded PNG chunk headers/CRCs against the bake without hashing every compressed byte.
fn source_stamp(gltf: &gltf::Gltf, buffers: &[Vec<u8>], index: usize) -> Option<u32> {
    let source = gltf.textures().nth(index)?.source();
    let gltf::image::Source::View { view, .. } = source.source() else {
        return None;
    };
    let bytes = buffers
        .get(view.buffer().index())?
        .get(view.offset()..view.offset().checked_add(view.length())?)?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut pos = 8usize;
    let mut stamp = 2166136261u32;
    while pos < bytes.len() {
        let header = bytes.get(pos..pos.checked_add(8)?)?;
        let length = u32::from_be_bytes(header[..4].try_into().ok()?) as usize;
        let end = pos.checked_add(length)?.checked_add(12)?;
        let crc = bytes.get(end - 4..end)?;
        for b in header.iter().chain(crc) {
            stamp = (stamp ^ u32::from(*b)).wrapping_mul(16777619);
        }
        pos = end;
    }
    Some(stamp)
}
