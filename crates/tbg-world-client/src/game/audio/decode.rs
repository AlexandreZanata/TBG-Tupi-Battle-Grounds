//! Audio manifest loader and pure-Rust OGG Vorbis decoder (`lewton`).

use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy::prelude::*;
use lewton::inside_ogg::OggStreamReader;
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use bevy::asset::{AssetLoader, LoadContext, io::Reader};

/// Unified playback sample rate used across native mixers and authored `.ogg` assets.
pub const TARGET_SAMPLE_RATE: u32 = 48_000;

/// Single decoded audio clip normalized to interleaved `f32` samples at 48 kHz.
#[derive(Clone, Debug)]
pub struct AudioClip {
    pub channels: u8,
    #[allow(dead_code)]
    pub sample_rate: u32,
    pub samples: Arc<[f32]>,
}

/// One asset entry from `assets/audio/manifest.json`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct AudioManifestEntry {
    pub id: String,
    pub path: String,
    pub category: String,
    #[serde(default)]
    pub entity_key: String,
    #[serde(default)]
    pub event: String,
    #[serde(default)]
    pub locale: String,
    #[serde(default)]
    pub character_id: String,
    #[serde(default)]
    pub region_key: String,
    #[serde(default)]
    pub duration_s: f32,
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    #[serde(default = "default_channels")]
    pub channels: u8,
    /// Schema 2: `weapon`, `creature`, `footstep`, `foley`, `impact` or `ui`. Empty on older entries.
    #[serde(default)]
    pub class: String,
    /// Authored level relative to the other cues of the mix.
    #[serde(default = "default_gain")]
    pub gain: f32,
    #[serde(default)]
    pub max_distance_m: Option<f32>,
    #[serde(default)]
    pub priority: Option<u8>,
    /// Ground a footstep belongs to. Empty fits any ground.
    #[serde(default)]
    pub surface: String,
}

#[derive(Debug, Deserialize)]
struct AudioManifestFile {
    #[serde(default)]
    assets: Vec<AudioManifestEntry>,
}

fn default_sample_rate() -> u32 {
    TARGET_SAMPLE_RATE
}

fn default_channels() -> u8 {
    1
}

fn default_gain() -> f32 {
    1.0
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn bounded_read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::{fs::File, io::Read};

    let mut content = Vec::new();
    File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut content)
        .ok()?;
    (content.len() as u64 <= limit).then_some(content)
}

/// Decodes raw `.ogg` Vorbis bytes into interleaved `f32` samples normalized to 48 kHz.
pub fn decode_ogg_bytes(bytes: &[u8]) -> Option<AudioClip> {
    decode_ogg(bytes, None)
}

pub(super) fn decode_ogg(bytes: &[u8], max_seconds: Option<u32>) -> Option<AudioClip> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    let source_channels = reader.ident_hdr.audio_channels;
    let source_rate = reader.ident_hdr.audio_sample_rate;
    if !(1..=2).contains(&source_channels) || source_rate == 0 {
        return None;
    }

    let max_samples = max_seconds
        .map(|seconds| u64::from(seconds) * u64::from(source_rate) * u64::from(source_channels));
    let mut interleaved = Vec::<f32>::new();
    loop {
        match reader.read_dec_packet_itl() {
            Ok(Some(packet)) => {
                if max_samples
                    .is_some_and(|limit| (interleaved.len() + packet.len()) as u64 > limit)
                {
                    return None;
                }
                interleaved.extend(packet.into_iter().map(|sample| f32::from(sample) / 32768.0));
            }
            Ok(None) => break,
            Err(_) if max_seconds.is_none() => break,
            Err(_) => return None,
        }
    }
    if interleaved.is_empty() {
        return None;
    }

    let samples = if source_rate == TARGET_SAMPLE_RATE {
        interleaved
    } else {
        resample_interleaved(
            &interleaved,
            usize::from(source_channels),
            source_rate,
            TARGET_SAMPLE_RATE,
        )
    };
    Some(AudioClip {
        channels: source_channels,
        sample_rate: TARGET_SAMPLE_RATE,
        samples: Arc::from(samples),
    })
}

fn resample_interleaved(input: &[f32], channels: usize, src_rate: u32, dst_rate: u32) -> Vec<f32> {
    let src_frames = input.len() / channels;
    if src_frames < 2 {
        return input.to_vec();
    }
    let dst_frames =
        ((src_frames as u64) * u64::from(dst_rate) / u64::from(src_rate)).max(1) as usize;
    let step = f64::from(src_rate) / f64::from(dst_rate);
    let mut out = Vec::with_capacity(dst_frames * channels);
    for frame in 0..dst_frames {
        let pos = (frame as f64) * step;
        let idx = (pos.floor() as usize).min(src_frames - 2);
        let frac = (pos - idx as f64) as f32;
        for ch in 0..channels {
            let a = input[idx * channels + ch];
            let b = input[(idx + 1) * channels + ch];
            out.push(a + (b - a) * frac);
        }
    }
    out
}

/// Client audio manifest index and lazy-decoded clip cache.
#[derive(Clone, Resource, Default)]
pub struct AudioBank {
    root: PathBuf,
    entries: Vec<AudioManifestEntry>,
    cache: HashMap<String, Option<Arc<AudioClip>>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) dialogue: super::dialogue_assets::DialogueAssets,
}

impl AudioBank {
    /// Parses manifest metadata and resets any cached clips.
    pub fn parse_manifest_str(&mut self, json: &str) -> Result<usize, ()> {
        let parsed: AudioManifestFile = serde_json::from_str(json).map_err(|_| ())?;
        self.entries = parsed.assets;
        self.cache.clear();
        Ok(self.entries.len())
    }

    /// Loads `<asset_root>/audio/manifest.json` on native or embedded manifest on web.
    pub fn load_from_asset_root(&mut self, asset_root: &str) -> usize {
        self.root = Path::new(asset_root).to_path_buf();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let audio = self.root.join("audio");
            self.dialogue = super::dialogue_assets::DialogueAssets::load(&audio);
            let manifest_path = audio.join("manifest.json");
            let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
                info!(
                    "Audio manifest not found at {}; running silent fallback",
                    manifest_path.display()
                );
                return 0;
            };
            match self.parse_manifest_str(&raw) {
                Ok(count) => {
                    info!("Loaded audio manifest ({count} cues)");
                    count
                }
                Err(()) => {
                    warn!(
                        "Malformed audio manifest at {}; running silent fallback",
                        manifest_path.display()
                    );
                    0
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            const WEB_MANIFEST: &str = include_str!("../../../../../assets/audio/manifest.json");
            self.parse_manifest_str(WEB_MANIFEST).unwrap_or(0)
        }
    }

    #[allow(dead_code)]
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn entry_by_id(&self, id: &str) -> Option<&AudioManifestEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn ambient_for_region(&self, region_key: &str) -> Option<&AudioManifestEntry> {
        self.entries
            .iter()
            .find(|e| e.category == "ambient" && e.region_key == region_key)
            .or_else(|| {
                self.entries
                    .iter()
                    .find(|e| e.category == "ambient" && e.region_key == "capital")
            })
            .or_else(|| self.entries.iter().find(|e| e.category == "ambient"))
    }

    pub fn entry(&self, index: usize) -> Option<&AudioManifestEntry> {
        self.entries.get(index)
    }

    #[cfg(test)]
    pub fn sfx_for_entity(&self, entity_key: &str, event: &str) -> Option<&AudioManifestEntry> {
        let first = *self.sfx_variants(entity_key, event, "").first()?;
        self.entries.get(first)
    }

    #[cfg(test)]
    pub fn weapon_sfx(&self, weapon_key: &str, event: &str) -> Option<&AudioManifestEntry> {
        let first = *self.weapon_variants(weapon_key, event).first()?;
        self.entries.get(first)
    }

    /// Entry indices of every variant of an entity event: the exact key, else its species family.
    /// A footstep prefers its `surface`, then an any-ground variant, then whatever exists.
    pub fn sfx_variants(&self, entity_key: &str, event: &str, surface: &str) -> Vec<usize> {
        let keyed = |key: &str| -> Vec<usize> {
            self.entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.category == "sfx" && e.entity_key == key && e.event == event)
                .map(|(index, _)| index)
                .collect()
        };
        let mut found = keyed(entity_key);
        if found.is_empty() {
            let family = species_family_fallback(entity_key);
            if family != entity_key {
                found = keyed(family);
            }
        }
        for wanted in [surface, ""] {
            if found.iter().any(|&i| self.entries[i].surface == wanted) {
                found.retain(|&i| self.entries[i].surface == wanted);
                break;
            }
        }
        found
    }

    /// A weapon's own variants. Handling sounds fall back to the shared `weapon` set, but each
    /// weapon keeps its own shot.
    pub fn weapon_variants(&self, weapon_key: &str, event: &str) -> Vec<usize> {
        let mut own = self.sfx_variants(weapon_key, event, "");
        if own.is_empty()
            && let Some(original) = recoloured_from(weapon_key)
        {
            own = self.sfx_variants(original, event, "");
        }
        if own.is_empty() && event != "shot" {
            return self.sfx_variants("weapon", event, "");
        }
        own
    }

    pub fn voices_for(
        &self,
        character_id: &str,
        locale_code: &str,
        event: &str,
    ) -> Vec<&AudioManifestEntry> {
        self.entries
            .iter()
            .filter(|e| {
                e.category == "voice"
                    && e.character_id == character_id
                    && e.locale == locale_code
                    && e.event == event
            })
            .collect()
    }

    /// Lazy-loads and caches an `.ogg` clip from the filesystem on native builds.
    pub fn load_clip(&mut self, id: &str) -> Option<Arc<AudioClip>> {
        if let Some(cached) = self.cache.get(id) {
            return cached.clone();
        }
        let rel = self.entry_by_id(id)?.path.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let clip = {
            let path = self.root.join("audio").join(&rel);
            std::fs::read(&path)
                .ok()
                .and_then(|bytes| decode_ogg_bytes(&bytes))
                .map(Arc::new)
        };
        #[cfg(target_arch = "wasm32")]
        let clip: Option<Arc<AudioClip>> = None;
        self.cache.insert(id.to_owned(), clip.clone());
        clip
    }

    /// Inserts a pre-decoded clip (used by web streaming and tests).
    #[allow(dead_code)]
    pub fn insert_cached_clip(&mut self, id: &str, clip: Option<Arc<AudioClip>>) {
        self.cache.insert(id.to_owned(), clip);
    }

    /// Whether a decode was already attempted, including one that failed.
    #[allow(dead_code)]
    pub fn is_cached(&self, id: &str) -> bool {
        self.cache.contains_key(id)
    }

    #[allow(dead_code)]
    pub fn cached_clip(&self, id: &str) -> Option<Arc<AudioClip>> {
        self.cache.get(id).and_then(|item| item.clone())
    }
}

/// ADR-0049: an apprentice weapon recolours an original and fires with its sounds.
fn recoloured_from(weapon_key: &str) -> Option<&'static str> {
    match weapon_key {
        "besta-aprendiz" => Some("besta-tupi"),
        "bacamarte-aprendiz" => Some("bacamarte-silex"),
        _ => None,
    }
}

/// Maps catalog mount/creature variant keys to shared audio family keys.
pub fn species_family_fallback(entity_key: &str) -> &str {
    if entity_key == "starter-mount"
        || entity_key.starts_with("raptor")
        || entity_key.starts_with("bandit-raider")
    {
        "raptor"
    } else if entity_key.starts_with("carnotaurus")
        || entity_key.starts_with("bandit-pillager")
        || entity_key.starts_with("bandit-marauder")
    {
        "carnotaurus"
    } else if entity_key.starts_with("ankylosaurus") {
        "ankylosaurus"
    } else if entity_key.starts_with("parasaurolophus") {
        "parasaurolophus"
    } else if entity_key.starts_with("triceratops") {
        "triceratops"
    } else if entity_key.starts_with("capybara") {
        "capybara"
    } else if entity_key.starts_with("toxodon") {
        "toxodon"
    } else if entity_key.starts_with("megatherium") {
        "megatherium"
    } else if entity_key.starts_with("irritator") {
        "irritator"
    } else if entity_key.starts_with("terror-bird") {
        "terror-bird"
    } else {
        entity_key
    }
}

/// Raw `.ogg` bytes loaded asynchronously by Bevy `AssetServer` on desktop browsers.
#[cfg(target_arch = "wasm32")]
#[derive(Asset, TypePath)]
pub struct OggBlobAsset(pub Vec<u8>);

#[cfg(target_arch = "wasm32")]
#[derive(Default, TypePath)]
pub struct OggBlobLoader;

#[cfg(target_arch = "wasm32")]
impl AssetLoader for OggBlobLoader {
    type Asset = OggBlobAsset;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(OggBlobAsset(bytes))
    }

    fn extensions(&self) -> &[&str] {
        &["ogg"]
    }
}
