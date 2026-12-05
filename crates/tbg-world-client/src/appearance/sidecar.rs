//! Parses the ART-016 `identity.bin` sidecar: sparse shape targets, joint deltas and module anchors.

use std::collections::HashMap;

use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    prelude::*,
};
use serde::Deserialize;

/// Levels of detail the family publishes.
pub const LODS: usize = 2;
const MAGIC: &[u8; 4] = b"TBGI";
const VERSION: u16 = 1;
const ENTRY_BYTES: usize = 16;
const POSITION_UNIT: f32 = 0.000_05;
const NORMAL_UNIT: f32 = 1.0 / 32_767.0;
/// A sidecar larger than this is refused before parsing.
const MAX_BYTES: usize = 64 << 20;

/// One vertex of a sparse target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparseDelta {
    pub index: u32,
    pub position: Vec3,
    pub normal: Vec3,
}

#[derive(Debug, Default)]
pub struct Target {
    pub name: String,
    /// Per-joint rest displacement at weight 1, in mesh space; empty for shape-only targets.
    pub joints: Vec<Vec3>,
    pub lods: [Vec<SparseDelta>; LODS],
}

#[derive(Debug, Default)]
pub struct Module {
    pub asset: String,
    /// Per LOD, the canonical vertex each module vertex rides on.
    pub anchors: [Vec<u32>; LODS],
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Reference {
    pub height_m: f32,
    pub skin_linear: [f32; 3],
    pub lip_linear: [f32; 3],
}

/// The decoded sidecar of the parametric human family.
#[derive(Asset, TypePath, Debug, Default)]
pub struct Sidecar {
    pub family: String,
    pub layout: String,
    pub reference: Reference,
    pub joints: Vec<String>,
    pub rest: Vec<Vec3>,
    pub vertices: [u32; LODS],
    pub targets: Vec<Target>,
    pub target_index: HashMap<String, usize>,
    pub layers: HashMap<String, u32>,
    pub modules: HashMap<String, Module>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SidecarError {
    Truncated,
    Magic,
    Version,
    Header,
    Range(&'static str),
    TooLarge,
}

impl std::fmt::Display for SidecarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "identity sidecar: {self:?}")
    }
}

impl std::error::Error for SidecarError {}

#[derive(Deserialize)]
struct Header {
    family: String,
    #[serde(default)]
    layout: String,
    reference: Reference,
    joints: Vec<String>,
    rest_joints: Block,
    lods: Vec<LodHeader>,
    #[serde(default)]
    targets: Vec<TargetHeader>,
    #[serde(default)]
    layers: Vec<LayerHeader>,
    #[serde(default)]
    modules: Vec<ModuleHeader>,
}

#[derive(Deserialize, Clone, Copy)]
struct Block {
    offset: usize,
    count: usize,
}

#[derive(Deserialize)]
struct LodHeader {
    lod: usize,
    vertices: u32,
}

#[derive(Deserialize)]
struct TargetHeader {
    name: String,
    joints: Option<Block>,
    #[serde(default)]
    lods: Vec<TargetLod>,
}

#[derive(Deserialize)]
struct TargetLod {
    lod: usize,
    offset: usize,
    count: usize,
}

#[derive(Deserialize)]
struct LayerHeader {
    id: String,
    index: u32,
}

#[derive(Deserialize)]
struct ModuleHeader {
    id: String,
    asset: String,
    #[serde(default)]
    lods: Vec<ModuleLod>,
}

#[derive(Deserialize)]
struct ModuleLod {
    lod: usize,
    vertices: usize,
    anchors: Offset,
}

#[derive(Deserialize)]
struct Offset {
    offset: usize,
}

impl Sidecar {
    pub fn parse(bytes: &[u8]) -> Result<Self, SidecarError> {
        if bytes.len() > MAX_BYTES {
            return Err(SidecarError::TooLarge);
        }
        let fixed = bytes.get(..12).ok_or(SidecarError::Truncated)?;
        if &fixed[..4] != MAGIC {
            return Err(SidecarError::Magic);
        }
        if u16::from_le_bytes([fixed[4], fixed[5]]) != VERSION {
            return Err(SidecarError::Version);
        }
        let header_len = u32::from_le_bytes([fixed[8], fixed[9], fixed[10], fixed[11]]) as usize;
        let header_end = 12usize
            .checked_add(header_len)
            .ok_or(SidecarError::Truncated)?;
        let header = bytes.get(12..header_end).ok_or(SidecarError::Truncated)?;
        let header: Header = serde_json::from_slice(header).map_err(|_| SidecarError::Header)?;
        let data_start = header_end.div_ceil(4) * 4;
        let data = bytes.get(data_start..).ok_or(SidecarError::Truncated)?;
        Self::from_parts(header, data)
    }

    fn from_parts(header: Header, data: &[u8]) -> Result<Self, SidecarError> {
        let joints = header.joints.len();
        let rest = read_vec3s(data, header.rest_joints, "rest_joints")?;
        if rest.len() != joints {
            return Err(SidecarError::Range("rest_joints"));
        }
        let mut vertices = [0; LODS];
        for lod in &header.lods {
            *vertices
                .get_mut(lod.lod)
                .ok_or(SidecarError::Range("lod"))? = lod.vertices;
        }
        let mut targets = Vec::with_capacity(header.targets.len());
        for target in header.targets {
            targets.push(read_target(data, target, joints, &vertices)?);
        }
        let target_index = targets
            .iter()
            .enumerate()
            .map(|(index, target)| (target.name.clone(), index))
            .collect();
        let mut modules = HashMap::new();
        for module in header.modules {
            let mut anchors: [Vec<u32>; LODS] = Default::default();
            for lod in module.lods {
                let slot = anchors
                    .get_mut(lod.lod)
                    .ok_or(SidecarError::Range("module lod"))?;
                *slot = read_u32s(data, lod.anchors.offset, lod.vertices, vertices[lod.lod])?;
            }
            modules.insert(
                module.id,
                Module {
                    asset: module.asset,
                    anchors,
                },
            );
        }
        Ok(Self {
            family: header.family,
            layout: header.layout,
            reference: header.reference,
            joints: header.joints,
            rest,
            vertices,
            targets,
            target_index,
            layers: header
                .layers
                .into_iter()
                .map(|layer| (layer.id, layer.index))
                .collect(),
            modules,
        })
    }

    pub fn target(&self, name: &str) -> Option<&Target> {
        self.target_index
            .get(name)
            .map(|index| &self.targets[*index])
    }
}

fn read_target(
    data: &[u8],
    header: TargetHeader,
    joints: usize,
    vertices: &[u32; LODS],
) -> Result<Target, SidecarError> {
    let joint_deltas = match header.joints {
        Some(block) if block.count > 0 => {
            if block.count != joints {
                return Err(SidecarError::Range("target joints"));
            }
            read_vec3s(data, block, "target joints")?
        }
        _ => Vec::new(),
    };
    let mut lods: [Vec<SparseDelta>; LODS] = Default::default();
    for lod in header.lods {
        let limit = *vertices
            .get(lod.lod)
            .ok_or(SidecarError::Range("target lod"))?;
        let bytes = slice(data, lod.offset, lod.count, ENTRY_BYTES)?;
        let mut entries = Vec::with_capacity(lod.count);
        for entry in bytes.chunks_exact(ENTRY_BYTES) {
            let index = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
            if index >= limit {
                return Err(SidecarError::Range("target vertex"));
            }
            let i16_at = |at: usize| f32::from(i16::from_le_bytes([entry[at], entry[at + 1]]));
            entries.push(SparseDelta {
                index,
                position: Vec3::new(i16_at(4), i16_at(6), i16_at(8)) * POSITION_UNIT,
                normal: Vec3::new(i16_at(10), i16_at(12), i16_at(14)) * NORMAL_UNIT,
            });
        }
        lods[lod.lod] = entries;
    }
    Ok(Target {
        name: header.name,
        joints: joint_deltas,
        lods,
    })
}

fn slice(data: &[u8], offset: usize, count: usize, size: usize) -> Result<&[u8], SidecarError> {
    let len = count.checked_mul(size).ok_or(SidecarError::Truncated)?;
    let end = offset.checked_add(len).ok_or(SidecarError::Truncated)?;
    data.get(offset..end).ok_or(SidecarError::Truncated)
}

fn read_vec3s(data: &[u8], block: Block, what: &'static str) -> Result<Vec<Vec3>, SidecarError> {
    let bytes = slice(data, block.offset, block.count, 12)?;
    let values: Vec<Vec3> = bytes
        .chunks_exact(12)
        .map(|chunk| {
            let f = |at: usize| {
                f32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
            };
            Vec3::new(f(0), f(4), f(8))
        })
        .collect();
    if values.iter().any(|value| !value.is_finite()) {
        return Err(SidecarError::Range(what));
    }
    Ok(values)
}

fn read_u32s(
    data: &[u8],
    offset: usize,
    count: usize,
    limit: u32,
) -> Result<Vec<u32>, SidecarError> {
    let bytes = slice(data, offset, count, 4)?;
    let values: Vec<u32> = bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if values.iter().any(|value| *value >= limit) {
        return Err(SidecarError::Range("module anchor"));
    }
    Ok(values)
}

#[derive(Default, TypePath)]
pub struct SidecarLoader;

impl AssetLoader for SidecarLoader {
    type Asset = Sidecar;
    type Settings = ();
    type Error = Box<dyn std::error::Error + Send + Sync>;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> Result<Sidecar, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Sidecar::parse(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["bin"]
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a sidecar with `joints` joints at the origin and the given targets.
    pub(crate) fn build(
        joints: usize,
        vertices: u32,
        targets: &[(&str, Vec<SparseDelta>)],
    ) -> Vec<u8> {
        let mut data = Vec::new();
        let rest_offset = data.len();
        for _ in 0..joints {
            data.extend_from_slice(&[0u8; 12]);
        }
        let mut target_headers = Vec::new();
        for (name, deltas) in targets {
            let offset = data.len();
            for delta in deltas {
                data.extend_from_slice(&delta.index.to_le_bytes());
                for value in delta.position.to_array() {
                    data.extend_from_slice(&((value / POSITION_UNIT).round() as i16).to_le_bytes());
                }
                for value in delta.normal.to_array() {
                    data.extend_from_slice(&((value / NORMAL_UNIT).round() as i16).to_le_bytes());
                }
            }
            target_headers.push(serde_json::json!({
                "name": name,
                "joints": {"offset": 0, "count": 0},
                "lods": [{"lod": 0, "offset": offset, "count": deltas.len()}],
            }));
        }
        let header = serde_json::json!({
            "family": "identity_human",
            "reference": {"height_m": 1.75, "skin_linear": [0.3, 0.2, 0.1], "lip_linear": [0.3, 0.1, 0.1]},
            "joints": (0..joints).map(|i| format!("j{i}")).collect::<Vec<_>>(),
            "rest_joints": {"offset": rest_offset, "count": joints},
            "lods": [{"lod": 0, "vertices": vertices}, {"lod": 1, "vertices": vertices}],
            "targets": target_headers,
        })
        .to_string();
        let mut bytes = b"TBGI".to_vec();
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&(header.len() as u32).to_le_bytes());
        bytes.extend_from_slice(header.as_bytes());
        while bytes.len() % 4 != 0 {
            bytes.push(0);
        }
        bytes.extend_from_slice(&data);
        bytes
    }

    #[test]
    fn art016_sidecar_round_trips_sparse_targets() {
        let delta = SparseDelta {
            index: 2,
            position: Vec3::new(0.01, -0.02, 0.003),
            normal: Vec3::new(0.0, 0.5, -0.25),
        };
        let sidecar = Sidecar::parse(&build(3, 4, &[("body.fat+", vec![delta])])).unwrap();
        let target = sidecar.target("body.fat+").unwrap();
        assert_eq!(target.lods[0].len(), 1);
        let got = target.lods[0][0];
        assert_eq!(got.index, 2);
        assert!(got.position.distance(delta.position) < POSITION_UNIT);
        assert!(got.normal.distance(delta.normal) < 2.0 * NORMAL_UNIT);
        assert_eq!(sidecar.rest.len(), 3);
    }

    #[test]
    fn art016_sidecar_rejects_bad_input_without_panicking() {
        let good = build(
            2,
            4,
            &[(
                "face.width+",
                vec![SparseDelta {
                    index: 3,
                    position: Vec3::X * 0.001,
                    normal: Vec3::ZERO,
                }],
            )],
        );
        assert_eq!(Sidecar::parse(b"TBG").err(), Some(SidecarError::Truncated));
        let mut magic = good.clone();
        magic[0] = b'X';
        assert_eq!(Sidecar::parse(&magic).err(), Some(SidecarError::Magic));
        let mut version = good.clone();
        version[4] = 9;
        assert_eq!(Sidecar::parse(&version).err(), Some(SidecarError::Version));
        let out_of_range = build(
            2,
            3,
            &[(
                "face.width+",
                vec![SparseDelta {
                    index: 3,
                    position: Vec3::ZERO,
                    normal: Vec3::ZERO,
                }],
            )],
        );
        assert_eq!(
            Sidecar::parse(&out_of_range).err(),
            Some(SidecarError::Range("target vertex"))
        );
        let truncated = &good[..good.len() - 4];
        assert_eq!(
            Sidecar::parse(truncated).err(),
            Some(SidecarError::Truncated)
        );
    }
}
