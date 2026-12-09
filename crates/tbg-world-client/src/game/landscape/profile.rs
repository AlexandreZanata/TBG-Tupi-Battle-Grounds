//! Typed landscape profiles read from `assets/presentation/landscapes.json` (ADR-0068).
//!
//! A preset describes one environment identity: its atmosphere, the distant silhouettes drawn
//! by the sky dome (FAR), the decorative skirt and far clusters beyond the bounds (MID), the
//! playable relief and the near dressing. A region names its preset and may replace whole
//! sections; a region without an entry falls back to its biome's preset.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;
use tbg_world_core::content::RegionBiome;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct File {
    pub schema_version: u32,
    /// Preset used by a region without its own entry, per biome.
    pub biome_defaults: BTreeMap<String, String>,
    pub presets: BTreeMap<String, Preset>,
    pub regions: BTreeMap<String, RegionEntry>,
}

/// One environment identity. Every section is required in a preset.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Preset {
    /// Key of an atmosphere table in `scene::atmosphere::profiles`.
    pub atmosphere: String,
    pub horizon: Horizon,
    pub relief: Relief,
    pub skirt: Skirt,
    pub far: Far,
    pub near: Near,
}

/// A region's choice of preset, with optional whole-section replacements.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct RegionEntry {
    pub preset: String,
    #[serde(default)]
    pub atmosphere: Option<String>,
    #[serde(default)]
    pub horizon: Option<Horizon>,
    #[serde(default)]
    pub relief: Option<Relief>,
    #[serde(default)]
    pub skirt: Option<Skirt>,
    #[serde(default)]
    pub far: Option<Far>,
    #[serde(default)]
    pub near: Option<Near>,
}

/// Distant silhouette families mixed by weight; each tier draws their sum.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub(in crate::game) struct Families {
    /// Rounded hill ranges from the shared noise.
    pub hills: f32,
    /// Asymmetric dune chains with steep slip faces.
    pub dunes: f32,
    /// Flat-topped mesas, buttes and canyon walls.
    pub mesas: f32,
    /// Jagged ridged peaks; with a snowline they become snow ranges and glaciers.
    pub peaks: f32,
    /// Volcanic cones over basalt shelves.
    pub cones: f32,
    /// Continuous canopy over rolling hills with conifer spires.
    pub canopy: f32,
    /// Fortification walls, towers and ruins along arid ridges.
    pub forts: f32,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Tier {
    /// Radius of the tier's ring around the region centre; sets its parallax and haze.
    pub distance_m: f32,
    /// Height of the tallest silhouette on the ring.
    pub height_m: f32,
}

/// A valley opening in every tier, such as a river leaving the basin.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Gap {
    /// Compass bearing: 0 north (+z), 90 east (+x).
    pub azimuth_deg: f32,
    pub width_deg: f32,
    /// Share of the silhouette removed at the gap's centre.
    pub depth: f32,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Horizon {
    pub families: Families,
    /// Far, middle and near tiers.
    pub tiers: [Tier; 3],
    /// Feature frequency; 1 is the reference spacing.
    pub roughness: f32,
    /// Base silhouette colour (sRGB) before haze.
    pub tint: [f32; 3],
    /// Snow, canopy crown or rim accent colour (sRGB).
    pub accent: [f32; 3],
    /// Fraction of a silhouette's height above which the accent (snow) shows; 1 disables it.
    pub snowline: f32,
    /// Ash plume strength over volcanic cones.
    pub plume: f32,
    #[serde(default)]
    pub gaps: Vec<Gap>,
}

/// Playable relief shapes; all stay inside the slope and amplitude bounds.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum ReliefStyle {
    /// Gentle rises and hollows from smooth noise.
    Rolling,
    /// Long low swells across the prevailing wind.
    Swells,
    /// Rounded hummocks and kettle hollows.
    Hummocks,
    /// Broad steps with soft risers, eroded benches.
    Benches,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Relief {
    pub style: ReliefStyle,
    /// Peak-to-peak height range of the walkable floor.
    pub amplitude_m: f32,
    /// Typical distance between two crests.
    pub wavelength_m: f32,
    /// Steepest walkable slope.
    pub max_slope_deg: f32,
    /// Extra rise in the last metres before the bounds, part of the amplitude budget.
    pub edge_rise_m: f32,
}

/// Decorative relief beyond the walkable bounds.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum SkirtStyle {
    ForestHills,
    DuneSea,
    Mesas,
    Glacial,
    Volcanic,
    AridHills,
    RiverLowland,
    Escarpment,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Skirt {
    pub style: SkirtStyle,
    /// Height of the tallest decorative relief.
    pub height_m: f32,
    /// How far the skirt reaches past the bounds.
    pub reach_m: f32,
    pub wavelength_m: f32,
    /// Prevailing wind bearing for dunes and swells: 0 north, 90 east.
    #[serde(default)]
    pub wind_deg: f32,
}

/// Simplified distant objects grouped into a few merged meshes.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum ClusterKind {
    Broadleaf,
    Conifer,
    SnowConifer,
    TreeFern,
    Deadwood,
    Shrub,
    Boulder,
    Spire,
    Butte,
    Basalt,
    Ruin,
    Tower,
    Camp,
    Ice,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Cluster {
    pub kind: ClusterKind,
    /// Objects per 100 m² of band.
    pub density: f32,
    /// Distance band past the bounds.
    pub from_m: f32,
    pub to_m: f32,
    pub scale: [f32; 2],
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Far {
    pub clusters: Vec<Cluster>,
}

/// Walk-through ground cover communities.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum Cover {
    Frontier,
    Oasis,
    Tundra,
    Ashland,
    Badland,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum Shore {
    Marsh,
    Oasis,
    Frozen,
    Ash,
}

/// What closes the walkable bounds where no passage leaves.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum Border {
    Forest,
    Dunes,
    Glacier,
    Basalt,
    Ruins,
    Escarpment,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Near {
    pub cover: Cover,
    pub shore: Shore,
    pub border: Border,
}

static CATALOG: LazyLock<File> = LazyLock::new(|| {
    let file: File = serde_json::from_str(include_str!(
        "../../../../../assets/presentation/landscapes.json"
    ))
    .expect("bundled landscape profiles");
    if let Err(problem) = super::validation::check(&file) {
        panic!("bundled landscape profiles: {problem}");
    }
    file
});

pub(in crate::game) fn catalog() -> &'static File {
    &CATALOG
}

fn biome_key(biome: RegionBiome) -> &'static str {
    match biome {
        RegionBiome::Frontier => "frontier",
        RegionBiome::Scorched => "scorched",
        RegionBiome::SandDesert => "sand_desert",
        RegionBiome::FrozenDesert => "frozen_desert",
    }
}

impl File {
    /// The resolved profile of a region: its entry over its preset, or its biome's preset.
    pub(in crate::game) fn resolve(&self, key: &str, biome: RegionBiome) -> Preset {
        let Some(entry) = self.regions.get(key) else {
            return self.preset_for_biome(biome);
        };
        let Some(base) = self.presets.get(&entry.preset) else {
            return self.preset_for_biome(biome);
        };
        Preset {
            atmosphere: entry
                .atmosphere
                .clone()
                .unwrap_or_else(|| base.atmosphere.clone()),
            horizon: entry
                .horizon
                .clone()
                .unwrap_or_else(|| base.horizon.clone()),
            relief: entry.relief.unwrap_or(base.relief),
            skirt: entry.skirt.unwrap_or(base.skirt),
            far: entry.far.clone().unwrap_or_else(|| base.far.clone()),
            near: entry.near.unwrap_or(base.near),
        }
    }

    fn preset_for_biome(&self, biome: RegionBiome) -> Preset {
        self.biome_defaults
            .get(biome_key(biome))
            .and_then(|name| self.presets.get(name))
            .or_else(|| self.presets.values().next())
            .cloned()
            .expect("validated profiles hold a preset")
    }
}

/// The resolved landscape of a region.
pub(in crate::game) fn resolve(key: &str, biome: RegionBiome) -> Preset {
    catalog().resolve(key, biome)
}
