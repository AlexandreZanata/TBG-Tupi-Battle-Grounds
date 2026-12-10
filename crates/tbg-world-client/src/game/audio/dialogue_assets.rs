//! C014-I02/I05: bounded native decoding of hash-checked, approved dialogue clips.

use std::{
    collections::{HashMap, VecDeque, hash_map::Entry},
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::decode::{AudioClip, TARGET_SAMPLE_RATE, bounded_read, decode_ogg};

const MAX_INDEX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_CLIP_BYTES: u64 = 384 * 1024;
const MAX_CUES: usize = 4096;
const CACHE_CLIPS: usize = 12;

#[derive(Deserialize)]
struct Manifest {
    version: u8,
    entries: Vec<Cue>,
}

#[derive(Deserialize)]
struct Cue {
    locale: String,
    npc: String,
    cue: String,
    path: String,
    file_sha256: String,
    status: String,
}

#[derive(Clone, Default)]
pub(super) struct DialogueAssets {
    by_id: HashMap<String, (PathBuf, String)>,
    cache: VecDeque<(String, Arc<AudioClip>)>,
}

pub(super) fn id(locale: &str, npc: &str, cue: &str) -> String {
    format!("{locale}/{npc}/{cue}")
}

fn component(s: &str, limit: usize) -> bool {
    !s.is_empty()
        && s.len() <= limit
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

impl DialogueAssets {
    pub(super) fn load(audio_root: &Path) -> Self {
        #[cfg(debug_assertions)]
        if let Some(root) = std::env::var_os("TBG_ORIGINS_DIALOGUE_REVIEW_ROOT") {
            return Self::read(
                Path::new(&root),
                "review-index.json",
                "pending_owner_review",
            )
            .unwrap_or_default();
        }
        let root = audio_root.join("dialogue");
        if root.is_symlink() {
            return Self::default();
        }
        Self::read(&root, "manifest.json", "owner_approved").unwrap_or_default()
    }

    fn read(root: &Path, index: &str, status: &str) -> Option<Self> {
        let root = root.canonicalize().ok()?;
        let manifest = bounded_read(&root.join(index), MAX_INDEX_BYTES)?;
        let manifest: Manifest = serde_json::from_slice(&manifest).ok()?;
        if manifest.version != 1 || manifest.entries.len() > MAX_CUES {
            return None;
        }
        let mut by_id = HashMap::with_capacity(manifest.entries.len());
        for row in manifest.entries {
            if row.status != status
                || !matches!(row.locale.as_str(), "pt_br" | "en_us")
                || !component(&row.npc, 64)
                || !component(&row.cue, 80)
                || row.file_sha256.len() != 64
                || !row
                    .file_sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                return None;
            }
            let cue_id = id(&row.locale, &row.npc, &row.cue);
            if row.path != format!("{cue_id}.ogg") {
                return None;
            }
            let path = root.join(&row.path);
            match by_id.entry(cue_id) {
                Entry::Vacant(slot) => slot.insert((path, row.file_sha256)),
                Entry::Occupied(_) => return None,
            };
        }
        Some(Self {
            by_id,
            cache: VecDeque::new(),
        })
    }

    pub(super) fn contains(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    pub(super) fn clip(&mut self, id: &str) -> Option<Arc<AudioClip>> {
        if let Some(index) = self.cache.iter().position(|(key, _)| key == id) {
            let value = self.cache.remove(index)?;
            let clip = value.1.clone();
            self.cache.push_back(value);
            return Some(clip);
        }
        let (path, hash) = self.by_id.get(id)?;
        if path.canonicalize().ok()? != *path {
            return None;
        }
        let data = bounded_read(path, MAX_CLIP_BYTES)?;
        if format!("{:x}", Sha256::digest(&data)) != *hash {
            return None;
        }
        let clip = decode_ogg(&data, Some(27))?;
        if clip.channels != 1 || clip.samples.len() > (TARGET_SAMPLE_RATE * 27) as usize {
            return None;
        }
        let clip = Arc::new(clip);
        if self.cache.len() >= CACHE_CLIPS {
            self.cache.pop_front();
        }
        self.cache.push_back((id.to_owned(), clip.clone()));
        Some(clip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn c014_i02_i05_rejects_pending_and_redirected_clips_in_distribution() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let temp = std::env::temp_dir().join(format!(
            "tbg-dialogue-{}-{}",
            std::process::id(),
            now.as_nanos()
        ));
        fs::create_dir(&temp).unwrap();
        let root = temp.as_path();
        let path = "pt_br/resident-aruan/bark-1.ogg";
        let cue = |status: &str, path: &str| {
            serde_json::json!({
                "version": 1,
                "entries": [{
                    "locale": "pt_br", "npc": "resident-aruan", "cue": "bark-1", "path": path,
                    "file_sha256": "a".repeat(64), "status": status,
                }]
            })
            .to_string()
        };
        let index = root.join("manifest.json");
        fs::write(&index, cue("pending_owner_review", path)).unwrap();
        assert!(DialogueAssets::read(root, "manifest.json", "owner_approved").is_none());
        fs::write(&index, cue("owner_approved", "../other.ogg")).unwrap();
        assert!(DialogueAssets::read(root, "manifest.json", "owner_approved").is_none());
        fs::write(&index, cue("owner_approved", path)).unwrap();
        let mut bank = DialogueAssets::read(root, "manifest.json", "owner_approved").unwrap();
        assert!(bank.contains("pt_br/resident-aruan/bark-1"));
        assert!(bank.clip("pt_br/resident-aruan/bark-1").is_none());
        let clip = root.join(path);
        fs::create_dir_all(clip.parent().unwrap()).unwrap();
        fs::write(clip, "this is not the authorized recording").unwrap();
        assert!(bank.clip("pt_br/resident-aruan/bark-1").is_none());
        fs::remove_dir_all(temp).unwrap();
    }
}
