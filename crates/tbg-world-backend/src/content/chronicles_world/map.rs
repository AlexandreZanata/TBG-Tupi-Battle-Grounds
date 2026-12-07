//! Minimal read model of world region documents for the Chronicles cross-check: risk tiers, places, residents and spawns.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::{RiskNotice, canonical_id_key};

#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct Rect {
    min_x_cm: i32,
    min_z_cm: i32,
    max_x_cm: i32,
    max_z_cm: i32,
}

impl Rect {
    fn contains(self, (x, z): Pos) -> bool {
        self.min_x_cm <= x && x <= self.max_x_cm && self.min_z_cm <= z && z <= self.max_z_cm
    }

    fn center(self) -> Pos {
        (
            (self.min_x_cm + self.max_x_cm) / 2,
            (self.min_z_cm + self.max_z_cm) / 2,
        )
    }
}

/// A point on the region floor, in centimetres.
pub(super) type Pos = (i32, i32);

/// The canonical spatial risk tier (`ADR-0057`), mirrored from the world core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Tier {
    Green,
    Yellow,
    Red,
}

impl Tier {
    /// The notice an explorer must read before acting in this tier (`ADR-0067` C-R02).
    pub(super) fn notice(self) -> RiskNotice {
        match self {
            Self::Green => RiskNotice::Safe,
            Self::Yellow => RiskNotice::Wild,
            Self::Red => RiskNotice::Lawless,
        }
    }
}

#[derive(Deserialize)]
struct Identified {
    id: String,
    #[serde(default)]
    x_cm: i32,
    #[serde(default)]
    z_cm: i32,
}

#[derive(Deserialize)]
struct Pad {
    id: String,
    bounds: Rect,
}

#[derive(Deserialize)]
struct Passage {
    id: String,
    trigger: Rect,
}

#[derive(Deserialize)]
struct Structure {
    id: String,
    kind: String,
    x_cm: i32,
    z_cm: i32,
}

#[derive(Deserialize)]
struct BanditTag {
    org: String,
}

#[derive(Deserialize)]
struct Elite {
    id: String,
    #[serde(default)]
    bandit: Option<BanditTag>,
}

#[derive(Deserialize)]
struct Species {
    id: String,
    #[serde(default)]
    bandit: Option<BanditTag>,
    #[serde(default)]
    elite: Option<Elite>,
}

#[derive(Deserialize)]
struct Resident {
    species: String,
}

#[derive(Deserialize)]
struct Territory {
    id: String,
    home_pad: String,
    #[serde(default)]
    residents: Vec<Resident>,
}

#[derive(Deserialize)]
struct Capability {
    id: String,
    availability: String,
}

#[derive(Deserialize)]
struct Service {
    npc: Identified,
    #[serde(default)]
    capabilities: Vec<Capability>,
}

/// One world region as the cross-check reads it; unknown fields are ignored on purpose.
#[derive(Deserialize)]
pub(super) struct RegionMap {
    pub(super) id: String,
    bounds: Rect,
    default_risk: Tier,
    #[serde(default)]
    safe_zones: Vec<Rect>,
    #[serde(default)]
    arrival_sanctuaries: Vec<Rect>,
    #[serde(default)]
    red_zones: Vec<Rect>,
    #[serde(default)]
    map_places: Vec<Identified>,
    #[serde(default)]
    obstacles: Vec<Rect>,
    #[serde(default)]
    water: Vec<Rect>,
    #[serde(default)]
    spawn_pads: Vec<Pad>,
    #[serde(default)]
    passages: Vec<Passage>,
    #[serde(default)]
    species: Vec<Species>,
    #[serde(default)]
    territories: Vec<Territory>,
    #[serde(default)]
    structures: Vec<Structure>,
    #[serde(default)]
    settlement_services: Vec<Service>,
}

/// A creature kind as the cross-check classifies it.
#[derive(Debug, Clone, Default)]
pub(super) struct SpeciesInfo {
    pub(super) elite: bool,
    pub(super) bandit_org: Option<String>,
}

/// Where a settlement resident stands and whether it hosts Chronicles quests.
#[derive(Debug, Clone)]
pub(super) struct ResidentInfo {
    pub(super) region: String,
    pub(super) pos: Pos,
    pub(super) hosts_quests: bool,
}

impl RegionMap {
    /// The canonical risk tier at a point: sanctuaries first, then red zones, then the default.
    pub(super) fn tier_at(&self, pos: Pos) -> Tier {
        if self
            .safe_zones
            .iter()
            .chain(&self.arrival_sanctuaries)
            .any(|r| r.contains(pos))
        {
            Tier::Green
        } else if self.red_zones.iter().any(|r| r.contains(pos)) {
            Tier::Red
        } else {
            self.default_risk
        }
    }

    pub(super) fn default_tier(&self) -> Tier {
        self.default_risk
    }

    pub(super) fn in_bounds(&self, pos: Pos) -> bool {
        self.bounds.contains(pos)
    }

    /// Inside the region bounds and outside every obstacle and water body.
    pub(super) fn walkable(&self, pos: Pos) -> bool {
        self.in_bounds(pos)
            && !self
                .obstacles
                .iter()
                .chain(&self.water)
                .any(|r| r.contains(pos))
    }

    pub(super) fn place(&self, id: &str) -> Option<Pos> {
        self.map_places
            .iter()
            .find(|p| p.id == id)
            .map(|p| (p.x_cm, p.z_cm))
    }

    pub(super) fn passage(&self, id: &str) -> Option<Pos> {
        self.passages
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.trigger.center())
    }

    /// A structure of kind `building`.
    pub(super) fn building(&self, id: &str) -> Option<Pos> {
        self.structures
            .iter()
            .find(|s| s.id == id && s.kind == "building")
            .map(|s| (s.x_cm, s.z_cm))
    }

    /// The home of a fauna territory: the centre of its spawn pad.
    pub(super) fn territory(&self, id: &str) -> Option<Pos> {
        let territory = self.territories.iter().find(|t| t.id == id)?;
        self.pad(&territory.home_pad)
    }

    fn pad(&self, id: &str) -> Option<Pos> {
        self.spawn_pads
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.bounds.center())
    }

    /// Species and elites of the region by canonical key.
    pub(super) fn species_info(&self) -> BTreeMap<String, SpeciesInfo> {
        let mut out = BTreeMap::new();
        for sp in &self.species {
            out.insert(
                canonical_id_key(&sp.id),
                SpeciesInfo {
                    elite: false,
                    bandit_org: sp.bandit.as_ref().map(|b| b.org.clone()),
                },
            );
            if let Some(e) = &sp.elite {
                let org = e.bandit.as_ref().or(sp.bandit.as_ref());
                out.insert(
                    canonical_id_key(&e.id),
                    SpeciesInfo {
                        elite: true,
                        bandit_org: org.map(|b| b.org.clone()),
                    },
                );
            }
        }
        out
    }

    /// Spawn points of a species (canonical key): territory homes hosting it, or hosting the
    /// species an elite leads. A territory whose spawn pad is missing yields no point.
    pub(super) fn spawn_points(&self, key: &str) -> Vec<Pos> {
        let leaders: Vec<String> = self
            .species
            .iter()
            .filter(|sp| {
                sp.elite
                    .as_ref()
                    .is_some_and(|e| canonical_id_key(&e.id) == key)
            })
            .map(|sp| canonical_id_key(&sp.id))
            .collect();
        self.territories
            .iter()
            .filter(|t| {
                t.residents.iter().any(|r| {
                    let k = canonical_id_key(&r.species);
                    k == key || leaders.contains(&k)
                })
            })
            .filter_map(|t| self.pad(&t.home_pad))
            .collect()
    }

    pub(super) fn residents(&self) -> impl Iterator<Item = (String, ResidentInfo)> + '_ {
        self.settlement_services.iter().map(|s| {
            let hosts_quests = s
                .capabilities
                .iter()
                .any(|c| c.id == "quests" && c.availability == "available");
            (
                s.npc.id.clone(),
                ResidentInfo {
                    region: self.id.clone(),
                    pos: (s.npc.x_cm, s.npc.z_cm),
                    hosts_quests,
                },
            )
        })
    }
}

/// Every region of the world catalog, indexed by region key.
pub(super) struct WorldMap {
    pub(super) regions: BTreeMap<String, RegionMap>,
    pub(super) residents: BTreeMap<String, ResidentInfo>,
}

impl WorldMap {
    pub(super) fn new(regions: Vec<RegionMap>) -> Self {
        let mut residents = BTreeMap::new();
        for r in &regions {
            residents.extend(r.residents());
        }
        let regions = regions.into_iter().map(|r| (r.id.clone(), r)).collect();
        Self { regions, residents }
    }

    /// The regions an objective counts in: the named one, or the whole world.
    pub(super) fn scope<'a>(&'a self, region: Option<&'a str>) -> Vec<&'a RegionMap> {
        match region {
            Some(r) => self.regions.get(r).into_iter().collect(),
            None => self.regions.values().collect(),
        }
    }
}
