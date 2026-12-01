//! Validation helpers for registry asset identifiers, LOD files, and attachment rules (ART-011).

use std::collections::BTreeMap;

use super::parse_json::{RawAttach, RawEntry, RawLod};
use super::{
    AssetEntry, AssetType, Attach, BINDABLE_KINDS, LOD_KEYS, LodFile, MAX_GLB_BYTES,
    MAX_PATH_BYTES, MEDIA_TYPE, RegistryError, malformed,
};

pub(super) fn is_identifier(value: &str, max: usize) -> bool {
    let mut bytes = value.bytes();
    value.len() <= max
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_clip_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 32
        && bytes.next().is_some_and(|first| first.is_ascii_uppercase())
        && bytes.all(|byte| byte.is_ascii_alphanumeric())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Mirrors the factory rule: relative, normalized, lowercase segments, no traversal.
pub fn is_safe_relative_path(value: &str) -> bool {
    let segments: Vec<&str> = value.split('/').collect();
    !value.is_empty()
        && value.len() <= MAX_PATH_BYTES
        && segments.len() >= 2
        && segments.iter().all(|segment| {
            let mut bytes = segment.bytes();
            *segment != "."
                && *segment != ".."
                && bytes
                    .next()
                    .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                && bytes.all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
                })
        })
}

pub(super) fn check_entry(id: &str, raw: RawEntry) -> Result<AssetEntry, RegistryError> {
    let asset_type = AssetType::parse(&raw.asset_type)
        .ok_or_else(|| malformed(format!("{id}: unknown type")))?;
    let base = format!("{}/{id}", asset_type.directory());
    let rig_ok = raw.rig.as_ref().is_none_or(|rig| is_identifier(rig, 64));
    let rig_allowed = !matches!(asset_type, AssetType::Environment | AssetType::Equipment);
    // Stand-in art may be static; final characters and creatures always carry a rig.
    let rig_missing = asset_type.needs_rig() && !raw.placeholder && raw.rig.is_none();
    if !rig_ok || rig_missing || (raw.rig.is_some() && !rig_allowed) {
        return Err(malformed(format!(
            "{id}: rig does not fit a {} asset",
            asset_type.label()
        )));
    }
    let visual_approved = match raw.visual_review.as_str() {
        "approved" => true,
        "pending" => false,
        _ => return Err(malformed(format!("{id}: unknown visual_review state"))),
    };
    if raw.license.is_empty() || raw.license.len() > 64 {
        return Err(RegistryError::new(
            "license.missing",
            format!("{id}: license is required"),
        ));
    }
    if raw.provenance.path != format!("{base}/provenance.json")
        || !is_sha256(&raw.provenance.sha256)
    {
        return Err(RegistryError::new(
            "license.missing",
            format!("{id}: provenance record"),
        ));
    }
    let lods = check_lods(id, &base, raw.lods.0)?;
    let mut definitions = Vec::new();
    for definition in raw.definitions {
        if !BINDABLE_KINDS.contains(&definition.kind.as_str()) {
            return Err(RegistryError::new(
                "registry.dangling_reference",
                format!("{id}: kind"),
            ));
        }
        definitions.push((definition.kind, definition.id));
    }
    let animations = raw.animations.0;
    if !animations
        .iter()
        .all(|(state, clip)| is_identifier(state, 32) && is_clip_name(clip))
    {
        return Err(malformed(format!("{id}: animation state or clip name")));
    }
    let locomotion = raw.locomotion_mm_per_s.0;
    if !locomotion
        .iter()
        .all(|(state, speed)| animations.contains_key(state) && (1..=20_000).contains(speed))
    {
        return Err(malformed(format!("{id}: locomotion speeds")));
    }
    let sockets = raw.sockets.0;
    if !sockets
        .iter()
        .all(|(key, node)| is_identifier(key, 32) && *node == format!("socket_{key}"))
    {
        return Err(malformed(format!("{id}: socket names")));
    }
    let attach = check_attach(id, asset_type, raw.attach)?;
    Ok(AssetEntry {
        asset_type,
        rig: raw.rig,
        placeholder: raw.placeholder,
        visual_approved,
        license: raw.license,
        provenance_path: raw.provenance.path,
        definitions,
        lods,
        animations,
        locomotion_mm_per_s: locomotion,
        sockets,
        attach,
    })
}

fn check_lods(
    id: &str,
    base: &str,
    mut raw: BTreeMap<String, RawLod>,
) -> Result<Vec<LodFile>, RegistryError> {
    let mut lods = Vec::new();
    for key in LOD_KEYS {
        let Some(lod) = raw.remove(key) else { break };
        if lod.path != format!("{base}/{key}.glb") || !is_safe_relative_path(&lod.path) {
            return Err(RegistryError::new(
                "registry.unsafe_path",
                format!("{id}: {}", lod.path),
            ));
        }
        if lod.bytes == 0 || lod.bytes > MAX_GLB_BYTES {
            return Err(RegistryError::new(
                "asset.size_exceeded",
                format!("{id}: {key} bytes"),
            ));
        }
        if lod.media_type != MEDIA_TYPE || !is_sha256(&lod.sha256) {
            return Err(malformed(format!("{id}: {key} media type or digest")));
        }
        lods.push(LodFile {
            path: lod.path,
            bytes: lod.bytes,
            sha256: lod.sha256,
            triangles: lod.triangles,
        });
    }
    if lods.is_empty() || !raw.is_empty() {
        return Err(malformed(format!(
            "{id}: lods must be contiguous from lod0"
        )));
    }
    Ok(lods)
}

fn check_attach(
    id: &str,
    asset_type: AssetType,
    raw: Option<RawAttach>,
) -> Result<Option<Attach>, RegistryError> {
    let error = || malformed(format!("{id}: attach does not fit the asset type"));
    let Some(raw) = raw else {
        return if asset_type == AssetType::Equipment {
            Err(error())
        } else {
            Ok(None)
        };
    };
    let rigs_ok = !raw.rigs.is_empty() && raw.rigs.iter().all(|rig| is_identifier(rig, 64));
    if asset_type != AssetType::Equipment || !rigs_ok {
        return Err(error());
    }
    match (raw.mode.as_str(), raw.socket) {
        ("socket", Some(socket)) if is_identifier(&socket, 32) => Ok(Some(Attach::Socket {
            socket,
            rigs: raw.rigs,
        })),
        ("skinned", None) => Ok(Some(Attach::Skinned { rigs: raw.rigs })),
        _ => Err(error()),
    }
}
