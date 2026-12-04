//! Declarative living profiles: breathing, idle behaviours and their limits for each rig family.

use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;

use super::gesture::Gesture;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Breathing {
    /// Shortest and longest resting cycle; each entity keeps one length inside it.
    pub cycle_seconds: [f32; 2],
    pub rest: f32,
    pub walk: f32,
    pub run: f32,
    pub combat: f32,
    pub recovery_seconds: f32,
    /// Chest expansion at intensity 1, as a fraction of its width.
    pub chest: f32,
    /// Spine extension and shoulder lift at intensity 1, in radians.
    pub lift: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Action {
    pub gesture: Gesture,
    pub weight: u32,
    pub amount: f32,
    pub seconds: [f32; 2],
    /// A ridden mount, or a seated rider, may only start actions that set this.
    pub mounted: bool,
    /// An authored animation state that replaces the procedural gesture when the model has it.
    pub clip: Option<String>,
}

#[derive(Debug)]
pub(super) struct Profile {
    pub breathing: Breathing,
    pub interval_seconds: [f32; 2],
    pub actions: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBook {
    schema_version: u32,
    rigs: BTreeMap<String, String>,
    assets: BTreeMap<String, String>,
    rider: String,
    profiles: BTreeMap<String, RawProfile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfile {
    breathing: Breathing,
    idle: RawIdle,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIdle {
    interval_seconds: [f32; 2],
    actions: Vec<RawAction>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAction {
    gesture: String,
    weight: u32,
    seconds: [f32; 2],
    #[serde(default = "one")]
    amount: f32,
    #[serde(default)]
    mounted: bool,
    #[serde(default)]
    clip: Option<String>,
}

fn one() -> f32 {
    1.0
}

/// Every profile, addressed by rig family, by a specific asset, or as the seated rider.
#[derive(Debug)]
pub(super) struct Book {
    profiles: Vec<Profile>,
    rigs: BTreeMap<String, usize>,
    assets: BTreeMap<String, usize>,
    rider: usize,
}

fn ordered(range: [f32; 2], low: f32, high: f32) -> bool {
    range[0].is_finite() && range[0] >= low && range[0] <= range[1] && range[1] <= high
}

fn breathing_ok(b: &Breathing) -> bool {
    let levels = [b.rest, b.walk, b.run, b.combat];
    ordered(b.cycle_seconds, 1.2, 14.0)
        && levels.iter().all(|v| (0.0..=1.5).contains(v))
        && (1.0..=60.0).contains(&b.recovery_seconds)
        && (0.0..=0.09).contains(&b.chest)
        && (0.0..=0.08).contains(&b.lift)
}

fn action(name: &str, raw: RawAction) -> Result<Action, String> {
    let gesture = Gesture::parse(&raw.gesture)
        .ok_or_else(|| format!("{name}: unknown gesture {:?}", raw.gesture))?;
    let clip_ok = raw.clip.as_ref().is_none_or(|clip| {
        (1..=32).contains(&clip.len()) && clip.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
    });
    if raw.weight == 0
        || raw.weight > 1000
        || !(0.0..=2.0).contains(&raw.amount)
        || !ordered(raw.seconds, 0.4, 30.0)
        || !clip_ok
    {
        return Err(format!("{name}: invalid action {:?}", raw.gesture));
    }
    Ok(Action {
        gesture,
        weight: raw.weight,
        amount: raw.amount,
        seconds: raw.seconds,
        mounted: raw.mounted,
        clip: raw.clip,
    })
}

impl Book {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let raw: RawBook = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if raw.schema_version != 1 {
            return Err("unsupported living profile schema".to_owned());
        }
        let mut index = BTreeMap::new();
        let mut profiles = Vec::new();
        for (name, profile) in raw.profiles {
            if !breathing_ok(&profile.breathing)
                || !ordered(profile.idle.interval_seconds, 2.0, 600.0)
                || profile.idle.actions.is_empty()
                || profile.idle.actions.len() > 32
            {
                return Err(format!("{name}: breathing or idle values are out of range"));
            }
            let actions = profile
                .idle
                .actions
                .into_iter()
                .map(|raw| action(&name, raw))
                .collect::<Result<Vec<_>, _>>()?;
            index.insert(name, profiles.len());
            profiles.push(Profile {
                breathing: profile.breathing,
                interval_seconds: profile.idle.interval_seconds,
                actions,
            });
        }
        let resolve = |map: BTreeMap<String, String>| {
            map.into_iter()
                .map(|(key, name)| {
                    let found = index.get(&name).copied();
                    found
                        .map(|profile| (key, profile))
                        .ok_or(format!("unknown living profile {name:?}"))
                })
                .collect::<Result<BTreeMap<_, _>, _>>()
        };
        let rider = *index.get(&raw.rider).ok_or("unknown rider profile")?;
        if !profiles[rider].actions.iter().all(|a| a.mounted) {
            return Err("every rider action must allow a mounted start".to_owned());
        }
        Ok(Self {
            rigs: resolve(raw.rigs)?,
            assets: resolve(raw.assets)?,
            rider,
            profiles,
        })
    }

    pub(super) fn profile(&self, index: usize) -> &Profile {
        &self.profiles[index]
    }

    /// The asset's own profile, else its rig family's. Unknown rigs have no living layer.
    pub(super) fn select(&self, asset: &str, rig: Option<&str>) -> Option<usize> {
        let family = rig.and_then(|rig| self.rigs.get(rig)).copied()?;
        Some(self.assets.get(asset).copied().unwrap_or(family))
    }

    /// A seated body breathes and fidgets as a rider, whatever it is on foot.
    pub(super) fn seated_or(&self, family: usize, seated: bool) -> usize {
        if seated { self.rider } else { family }
    }
}

pub(super) static BOOK: LazyLock<Book> = LazyLock::new(|| {
    Book::parse(include_str!(
        "../../../../../assets/presentation/living.json"
    ))
    .expect("bundled living presentation profiles")
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_profiles_cover_every_rigged_registry_asset() {
        let book = &*BOOK;
        let registry: serde_json::Value =
            serde_json::from_str(include_str!("../../../../../assets/registry.json")).unwrap();
        let assets = registry["assets"].as_object().unwrap();
        let mut covered = 0;
        for (id, entry) in assets {
            let kind = entry["type"].as_str().unwrap_or_default();
            let Some(rig) = entry["rig"].as_str() else {
                continue;
            };
            // ENV13: client-only ambient fauna is animated by `ambient_life`, not this book.
            if rig.starts_with("fauna_") {
                continue;
            }
            if kind == "creature" || kind == "character" {
                assert!(book.select(id, Some(rig)).is_some(), "{id} has no profile");
                covered += 1;
            }
        }
        assert!(covered >= 20);
    }

    #[test]
    fn rejects_unknown_gestures_and_ranges() {
        let text = include_str!("../../../../../assets/presentation/living.json");
        assert!(Book::parse(&text.replace("\"sniff_ground\"", "\"moonwalk\"")).is_err());
        assert!(Book::parse(&text.replace("\"chest\": 0.05,", "\"chest\": 0.5,")).is_err());
        assert!(
            Book::parse(&text.replace("\"rider\": \"rider\"", "\"rider\": \"raptor\"")).is_err()
        );
    }
}
