//! Clearance volumes (ART-015 V2): the capsules measured on each published human and weapon
//! (`assets/presentation/proxies.json`, written by `tools/assets/presentation/proxies.py`), and
//! their world placement on a live skeleton and a held weapon.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use super::bone_frames::BoneFrames;
use crate::assets::AimBones;

/// A capsule: the segment `a`–`b` swept by radius `r`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub r: f32,
}

/// The proxy bones' world transforms, composed once through a solve's bone frames, for the
/// volume code that reads them through a copyable lookup.
#[derive(Clone, Copy)]
pub(in crate::game) struct ProxyFrames([(Entity, Option<GlobalTransform>); 16]);

impl ProxyFrames {
    pub(in crate::game) fn compose(bones: &AimBones, frames: &mut BoneFrames) -> Self {
        Self(Bone::ALL.map(|bone| {
            let entity = bone.entity(bones);
            (entity, frames.world(entity))
        }))
    }

    pub(in crate::game) fn bone(&self, bone: Bone) -> Option<GlobalTransform> {
        self.0[bone as usize].1
    }

    pub(in crate::game) fn entity(&self, entity: Entity) -> Option<GlobalTransform> {
        self.0
            .iter()
            .find(|(e, _)| *e == entity)
            .and_then(|(_, world)| *world)
    }
}

/// The bones a body capsule may hang from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Bone {
    Pelvis,
    Spine01,
    Spine02,
    Spine03,
    Neck,
    Head,
    UpperarmL,
    UpperarmR,
    ForearmL,
    ForearmR,
    HandL,
    HandR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
}

impl Bone {
    pub(in crate::game) const ALL: [Self; 16] = [
        Self::Pelvis,
        Self::Spine01,
        Self::Spine02,
        Self::Spine03,
        Self::Neck,
        Self::Head,
        Self::UpperarmL,
        Self::UpperarmR,
        Self::ForearmL,
        Self::ForearmR,
        Self::HandL,
        Self::HandR,
        Self::ThighL,
        Self::ThighR,
        Self::ShinL,
        Self::ShinR,
    ];

    fn parse(name: &str) -> Result<Self, String> {
        Ok(match name {
            "pelvis" => Self::Pelvis,
            "spine_01" => Self::Spine01,
            "spine_02" => Self::Spine02,
            "spine_03" => Self::Spine03,
            "neck" => Self::Neck,
            "head" => Self::Head,
            "upperarm_l" => Self::UpperarmL,
            "upperarm_r" => Self::UpperarmR,
            "forearm_l" => Self::ForearmL,
            "forearm_r" => Self::ForearmR,
            "hand_l" => Self::HandL,
            "hand_r" => Self::HandR,
            "thigh_l" => Self::ThighL,
            "thigh_r" => Self::ThighR,
            "shin_l" => Self::ShinL,
            "shin_r" => Self::ShinR,
            other => return Err(format!("unknown proxy bone {other}")),
        })
    }

    pub(in crate::game) fn entity(self, bones: &AimBones) -> Entity {
        match self {
            Self::Pelvis => bones.pelvis,
            Self::Spine01 => bones.spine_01,
            Self::Spine02 => bones.spine_02,
            Self::Spine03 => bones.spine_03,
            Self::Neck => bones.neck,
            Self::Head => bones.head,
            Self::UpperarmL => bones.upperarm_l,
            Self::UpperarmR => bones.upperarm_r,
            Self::ForearmL => bones.forearm_l,
            Self::ForearmR => bones.forearm_r,
            Self::HandL => bones.hand_l,
            Self::HandR => bones.hand_r,
            Self::ThighL => bones.thigh_l,
            Self::ThighR => bones.thigh_r,
            Self::ShinL => bones.shin_l,
            Self::ShinR => bones.shin_r,
        }
    }
}

/// What a body capsule stands for in the weapon's clearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Part {
    /// Abdomen, chest, neck and head: a held weapon never enters them.
    Trunk,
    /// Thighs: a weapon lowered to load clears them too.
    Leg,
    /// Arms carry the weapon; they are checked offline, not pushed against at runtime.
    Arm,
}

#[derive(Clone, Debug)]
pub(in crate::game) struct BodyCapsule {
    pub name: String,
    pub part: Part,
    pub a: (Bone, Vec3),
    pub b: (Bone, Vec3),
    pub r: f32,
}

#[derive(Deserialize)]
struct RawBodyCapsule {
    name: String,
    a: (String, [f32; 3]),
    b: (String, [f32; 3]),
    r: f32,
}

#[derive(Deserialize)]
struct RawCapsule {
    a: [f32; 3],
    b: [f32; 3],
    r: f32,
}

#[derive(Deserialize)]
struct RawVolumes {
    schema_version: u32,
    bodies: std::collections::BTreeMap<String, Vec<RawBodyCapsule>>,
    weapons: std::collections::BTreeMap<String, Vec<RawCapsule>>,
}

pub(in crate::game) struct Volumes {
    bodies: Vec<(String, Vec<BodyCapsule>)>,
    weapons: Vec<(String, Vec<Capsule>)>,
}

fn part(name: &str) -> Part {
    if name.starts_with("thigh") {
        Part::Leg
    } else if name.starts_with("upperarm") || name.starts_with("forearm") {
        Part::Arm
    } else {
        Part::Trunk
    }
}

impl Volumes {
    fn parse(text: &str) -> Result<Self, String> {
        let raw: RawVolumes = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if raw.schema_version != 1 {
            return Err("proxies.json schema_version must be 1".to_owned());
        }
        let mut bodies = Vec::new();
        for (id, list) in raw.bodies {
            let mut capsules = Vec::new();
            for c in list {
                capsules.push(BodyCapsule {
                    part: part(&c.name),
                    a: (Bone::parse(&c.a.0)?, Vec3::from_array(c.a.1)),
                    b: (Bone::parse(&c.b.0)?, Vec3::from_array(c.b.1)),
                    r: c.r,
                    name: c.name,
                });
            }
            bodies.push((id, capsules));
        }
        let weapons = raw
            .weapons
            .into_iter()
            .map(|(id, list)| {
                let capsules = list
                    .into_iter()
                    .map(|c| Capsule {
                        a: Vec3::from_array(c.a),
                        b: Vec3::from_array(c.b),
                        r: c.r,
                    })
                    .collect();
                (id, capsules)
            })
            .collect();
        Ok(Self { bodies, weapons })
    }

    /// The capsules of a human, or of the base body for one that was not measured.
    pub(in crate::game) fn body(&self, id: &str) -> &[BodyCapsule] {
        self.bodies
            .iter()
            .find(|(key, _)| key == id)
            .or_else(|| self.bodies.iter().find(|(key, _)| key == "human_base"))
            .map_or(&[], |(_, list)| list)
    }

    /// The capsules of a weapon in its asset frame; none for one that was not measured.
    pub(in crate::game) fn weapon(&self, id: &str) -> &[Capsule] {
        self.weapons
            .iter()
            .find(|(key, _)| key == id)
            .map_or(&[], |(_, list)| list)
    }
}

pub(in crate::game) static VOLUMES: LazyLock<Volumes> = LazyLock::new(|| {
    let bundled = include_str!("../../../../../assets/presentation/proxies.json");
    let text = crate::game::presentation::authoring_override("proxies.json")
        .unwrap_or_else(|| bundled.to_owned());
    Volumes::parse(&text).expect("clearance volumes")
});

/// A body capsule placed on the skeleton's current pose, given each bone's world transform.
pub(in crate::game) fn place_body(
    capsule: &BodyCapsule,
    world: impl Fn(Bone) -> Option<GlobalTransform>,
) -> Option<Capsule> {
    let scale = |g: &GlobalTransform| g.scale().max_element().max(1e-3);
    let a = world(capsule.a.0)?;
    let b = world(capsule.b.0)?;
    Some(Capsule {
        a: a.transform_point(capsule.a.1),
        b: b.transform_point(capsule.b.1),
        r: capsule.r * scale(&a),
    })
}

/// A weapon capsule placed on the weapon's world transform.
pub(in crate::game) fn place_weapon(capsule: &Capsule, weapon: &GlobalTransform) -> Capsule {
    Capsule {
        a: weapon.transform_point(capsule.a),
        b: weapon.transform_point(capsule.b),
        r: capsule.r * weapon.scale().max_element().max(1e-3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_measured_human_and_ranged_weapon_has_volumes() {
        for id in [
            "human_base",
            "frontier_soldier",
            "relic_scout",
            "farmer_grower",
            "farmer_storekeeper",
            "farmer_carter",
        ] {
            let body = VOLUMES.body(id);
            assert!(body.iter().any(|c| c.name.starts_with("chest")), "{id}");
            assert!(body.iter().any(|c| c.name.starts_with("head")), "{id}");
            assert!(body.iter().all(|c| c.r > 0.02 && c.r < 0.25), "{id}");
        }
        for weapon in crate::game::mount_profile::WEAPONS {
            assert!(
                !VOLUMES.weapon(weapon.asset_id).is_empty(),
                "{}",
                weapon.asset_id
            );
        }
    }
}
