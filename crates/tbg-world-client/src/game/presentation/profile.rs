//! Weapon presentation profiles (ART-015): how each ranged weapon is held, aimed, fired and
//! reloaded, read from `assets/presentation/weapons.json` by the weapon's stable key.
//!
//! A weapon names a family (`long`, `sidearm`, `crossbow`, `bow`) and may override a few
//! values. Code never branches on a weapon ordinal: a new weapon is a new entry here plus
//! its asset (ART-015 "Objective and scope").

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use super::hands::{HANDS, HandPose};
use crate::assets::ARTICULATED_JOINTS;

/// Marker names in `CueKind::Foley` order. `mech` keeps the index the reload latch had.
pub(in crate::game) const MARKERS: [&str; 10] = [
    "mech", "contact", "draw", "nock", "latch", "ramrod", "prime", "cock", "close", "ready",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Side {
    Left,
    Right,
}

/// A palm frame (ART-015) the weapon offers a hand when its file carries no palm socket.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct PalmFallback {
    /// Asset-frame point, or `None` to start at the named legacy socket.
    pub at: Option<Vec3>,
    pub socket: Option<&'static str>,
    pub rotation: Quat,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct Recoil {
    pub back: f32,
    /// Muzzle climb and cant at the peak of the kick (radians).
    pub lift: f32,
    pub roll: f32,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct WeaponKey {
    pub t: f32,
    pub offset: Vec3,
    /// Pitch, yaw and roll in the aim basis (radians).
    pub turn: Vec3,
}

#[derive(Clone, Debug)]
pub(in crate::game) struct HandKey {
    pub t: f32,
    /// A weapon socket key, or `body.<socket>` for a socket of the holder.
    pub at: String,
    pub offset: Vec3,
    pub pose: HandPose,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::game) enum JointMotion {
    Rotate { axis: Vec3, radians: f32 },
    Translate(Vec3),
    Hide,
}

#[derive(Clone, Debug, Default)]
pub(in crate::game) struct Timeline {
    pub weapon: Vec<WeaponKey>,
    pub support: Vec<HandKey>,
    /// Per `ARTICULATED_JOINTS` index, `(t, value)` knots.
    pub components: Vec<(usize, Vec<[f32; 2]>)>,
    /// `(MARKERS index, t)`, sorted by time.
    pub markers: Vec<(u8, f32)>,
}

#[derive(Clone, Debug)]
pub(in crate::game) struct Profile {
    pub key: String,
    pub primary: Side,
    /// Socket-driven arms in third person too, not only in first person.
    pub third_person_pose: bool,
    pub ready: Vec3,
    pub sight: Vec3,
    pub roll: f32,
    pub primary_elbow: Vec3,
    pub support_elbow: Vec3,
    pub grip_primary: HandPose,
    pub grip_fire: HandPose,
    pub grip_support: HandPose,
    pub palm_primary: PalmFallback,
    pub palm_support: PalmFallback,
    pub stow: (Vec3, Vec3, f32),
    pub joints: Vec<(usize, JointMotion)>,
    pub aim_settle_s: f32,
    pub aim_components: Vec<(usize, f32)>,
    pub recoil: Recoil,
    pub fire: Timeline,
    pub reload: Timeline,
    pub reload_clip_weight: f32,
    /// Voice the `reload` cue when the reload starts. Off where the reload's step markers
    /// already carry the sequence the composite cue would repeat.
    pub voice_reload_start: bool,
}

impl Profile {
    pub(in crate::game) fn primary_socket(&self) -> &'static str {
        match self.primary {
            Side::Left => "weapon_left",
            Side::Right => "weapon_right",
        }
    }
}

#[derive(Deserialize)]
struct RawFrame {
    at: serde_json::Value,
    normal: [f32; 3],
    fingers: [f32; 3],
}

#[derive(Deserialize, Clone, Copy)]
struct RawRecoil {
    back: f32,
    lift: f32,
    roll: f32,
}

#[derive(Deserialize, Clone, Copy)]
struct RawStow {
    offset: [f32; 3],
    direction: [f32; 3],
    roll: f32,
}

#[derive(Deserialize)]
struct RawJoint {
    rotate: Option<[f32; 3]>,
    degrees: Option<f32>,
    translate: Option<[f32; 3]>,
    #[serde(default)]
    hide: bool,
}

#[derive(Deserialize)]
struct RawWeaponKey {
    t: f32,
    offset: [f32; 3],
    turn: [f32; 3],
}

#[derive(Deserialize)]
struct RawHandKey {
    t: f32,
    at: String,
    #[serde(default)]
    offset: [f32; 3],
    pose: String,
}

#[derive(Deserialize)]
struct RawTimeline {
    #[serde(default)]
    recoil: Option<RawRecoil>,
    #[serde(default)]
    clip_weight: Option<f32>,
    weapon: Vec<RawWeaponKey>,
    support: Vec<RawHandKey>,
    components: BTreeMap<String, Vec<[f32; 2]>>,
    markers: Vec<(String, f32)>,
}

#[derive(Deserialize)]
struct RawAim {
    settle_s: f32,
    components: BTreeMap<String, f32>,
}

#[derive(Deserialize)]
struct RawGrip {
    primary: String,
    fire: String,
    support: String,
}

#[derive(Deserialize)]
struct RawPalms {
    primary: RawFrame,
    support: RawFrame,
}

#[derive(Deserialize)]
struct RawFamily {
    primary_hand: String,
    third_person_pose: bool,
    ready: [f32; 3],
    sight: [f32; 3],
    roll: f32,
    primary_elbow: [f32; 3],
    support_elbow: [f32; 3],
    grip: RawGrip,
    palms: RawPalms,
    stow: RawStow,
    joints: BTreeMap<String, RawJoint>,
    aim: RawAim,
    fire: RawTimeline,
    reload: RawTimeline,
    voice_reload_start: bool,
}

#[derive(Deserialize, Default)]
struct RawOverrides {
    third_person_pose: Option<bool>,
    voice_reload_start: Option<bool>,
    stow: Option<RawStow>,
    fire_recoil: Option<RawRecoil>,
    /// Per-weapon joint travels (a ramrod's length, a stave's bend) replacing the family's.
    #[serde(default)]
    joints: BTreeMap<String, RawJoint>,
}

#[derive(Deserialize)]
struct RawWeapon {
    family: String,
    #[serde(default)]
    overrides: RawOverrides,
}

#[derive(Deserialize)]
struct RawBook {
    schema_version: u32,
    families: BTreeMap<String, RawFamily>,
    weapons: BTreeMap<String, RawWeapon>,
}

fn pose(name: &str) -> Result<HandPose, String> {
    HANDS
        .pose(name)
        .ok_or_else(|| format!("unknown hand pose {name}"))
}

fn joint_index(name: &str) -> Result<usize, String> {
    ARTICULATED_JOINTS
        .iter()
        .position(|joint| *joint == name)
        .ok_or_else(|| format!("unknown articulated joint {name}"))
}

/// An orthonormal palm frame from its palmar normal (+Y) and finger direction (+Z).
pub(in crate::game) fn palm_rotation(normal: Vec3, fingers: Vec3) -> Quat {
    let y = normal.normalize_or(Vec3::Y);
    let z = (fingers - y * fingers.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)).normalize()
}

fn frame(raw: &RawFrame) -> Result<PalmFallback, String> {
    let (at, socket) = match &raw.at {
        serde_json::Value::Array(_) => {
            let at: [f32; 3] = serde_json::from_value(raw.at.clone()).map_err(|e| e.to_string())?;
            (Some(Vec3::from_array(at)), None)
        }
        serde_json::Value::String(name) => (None, Some(socket_name(name)?)),
        _ => return Err("a palm `at` is a point or a socket key".to_owned()),
    };
    Ok(PalmFallback {
        at,
        socket,
        rotation: palm_rotation(Vec3::from_array(raw.normal), Vec3::from_array(raw.fingers)),
    })
}

/// Legacy socket keys a palm fallback may start from.
fn socket_name(name: &str) -> Result<&'static str, String> {
    ["grip_left", "grip_right", "hand_support", "hand_primary"]
        .into_iter()
        .find(|key| *key == name)
        .ok_or_else(|| format!("unknown palm socket {name}"))
}

fn ordered(t: &[f32]) -> bool {
    t.windows(2).all(|pair| pair[0] <= pair[1]) && t.iter().all(|t| (0.0..=1.0).contains(t))
}

fn timeline(raw: &RawTimeline) -> Result<Timeline, String> {
    let weapon: Vec<WeaponKey> = raw
        .weapon
        .iter()
        .map(|k| WeaponKey {
            t: k.t,
            offset: Vec3::from_array(k.offset),
            turn: Vec3::from_array(k.turn) * std::f32::consts::PI / 180.0,
        })
        .collect();
    let mut support = Vec::new();
    for key in &raw.support {
        support.push(HandKey {
            t: key.t,
            at: key.at.clone(),
            offset: Vec3::from_array(key.offset),
            pose: pose(&key.pose)?,
        });
    }
    let mut components = Vec::new();
    for (name, knots) in &raw.components {
        let times: Vec<f32> = knots.iter().map(|k| k[0]).collect();
        if knots.is_empty() || !ordered(&times) {
            return Err(format!("{name} knots must be ordered inside 0..1"));
        }
        components.push((joint_index(name)?, knots.clone()));
    }
    let mut markers = Vec::new();
    for (name, t) in &raw.markers {
        let index = MARKERS
            .iter()
            .position(|marker| marker == name)
            .ok_or_else(|| format!("unknown marker {name}"))?;
        markers.push((index as u8, *t));
    }
    markers.sort_by(|a, b| a.1.total_cmp(&b.1));
    let weapon_t: Vec<f32> = weapon.iter().map(|k| k.t).collect();
    let support_t: Vec<f32> = support.iter().map(|k| k.t).collect();
    let marker_t: Vec<f32> = markers.iter().map(|k| k.1).collect();
    if !ordered(&weapon_t) || !ordered(&support_t) || !ordered(&marker_t) {
        return Err("timeline keys must be ordered inside 0..1".to_owned());
    }
    Ok(Timeline {
        weapon,
        support,
        components,
        markers,
    })
}

fn joint_motion(name: &str, raw: &RawJoint) -> Result<(usize, JointMotion), String> {
    let motion = match (raw.rotate, raw.degrees, raw.translate, raw.hide) {
        (Some(axis), Some(degrees), None, false) => JointMotion::Rotate {
            axis: Vec3::from_array(axis).normalize_or(Vec3::X),
            radians: degrees.to_radians(),
        },
        (None, None, Some(offset), false) => JointMotion::Translate(Vec3::from_array(offset)),
        (None, None, None, true) => JointMotion::Hide,
        _ => return Err(format!("{name}: give rotate+degrees, translate or hide")),
    };
    Ok((joint_index(name)?, motion))
}

fn recoil(raw: RawRecoil) -> Recoil {
    Recoil {
        back: raw.back,
        lift: raw.lift.to_radians(),
        roll: raw.roll.to_radians(),
    }
}

fn stow(raw: RawStow) -> (Vec3, Vec3, f32) {
    (
        Vec3::from_array(raw.offset),
        Vec3::from_array(raw.direction),
        raw.roll,
    )
}

fn resolve(key: &str, family: &RawFamily, overrides: &RawOverrides) -> Result<Profile, String> {
    let primary = match family.primary_hand.as_str() {
        "left" => Side::Left,
        "right" => Side::Right,
        other => return Err(format!("{key}: unknown primary hand {other}")),
    };
    let mut joints = Vec::new();
    let inherited = family
        .joints
        .iter()
        .filter(|(name, _)| !overrides.joints.contains_key(*name));
    for (name, raw) in inherited.chain(&overrides.joints) {
        joints.push(joint_motion(name, raw)?);
    }
    let mut aim_components = Vec::new();
    for (name, value) in &family.aim.components {
        aim_components.push((joint_index(name)?, value.clamp(0.0, 1.0)));
    }
    let fire_recoil = overrides
        .fire_recoil
        .or(family.fire.recoil)
        .ok_or_else(|| format!("{key}: fire needs a recoil"))?;
    Ok(Profile {
        key: key.to_owned(),
        primary,
        third_person_pose: overrides
            .third_person_pose
            .unwrap_or(family.third_person_pose),
        ready: Vec3::from_array(family.ready),
        sight: Vec3::from_array(family.sight),
        roll: family.roll.to_radians(),
        primary_elbow: Vec3::from_array(family.primary_elbow),
        support_elbow: Vec3::from_array(family.support_elbow),
        grip_primary: pose(&family.grip.primary)?,
        grip_fire: pose(&family.grip.fire)?,
        grip_support: pose(&family.grip.support)?,
        palm_primary: frame(&family.palms.primary)?,
        palm_support: frame(&family.palms.support)?,
        stow: stow(overrides.stow.unwrap_or(family.stow)),
        joints,
        aim_settle_s: family.aim.settle_s.max(0.01),
        aim_components,
        recoil: recoil(fire_recoil),
        fire: timeline(&family.fire)?,
        reload: timeline(&family.reload)?,
        reload_clip_weight: family.reload.clip_weight.unwrap_or(1.0).clamp(0.0, 1.0),
        voice_reload_start: overrides
            .voice_reload_start
            .unwrap_or(family.voice_reload_start),
    })
}

pub(in crate::game) struct Book {
    pub profiles: Vec<Profile>,
}

impl Book {
    fn parse(text: &str) -> Result<Self, String> {
        let raw: RawBook = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if raw.schema_version != 1 {
            return Err("weapons.json schema_version must be 1".to_owned());
        }
        let mut profiles = Vec::new();
        for (key, weapon) in &raw.weapons {
            let family = raw
                .families
                .get(&weapon.family)
                .ok_or_else(|| format!("{key}: unknown family {}", weapon.family))?;
            profiles.push(resolve(key, family, &weapon.overrides)?);
        }
        Ok(Self { profiles })
    }

    /// The profile of the weapon with this stable key, or the first one.
    pub(in crate::game) fn get(&self, key: &str) -> &Profile {
        self.profiles
            .iter()
            .find(|profile| profile.key == key)
            .unwrap_or(&self.profiles[0])
    }
}

pub(in crate::game) static WEAPONS: LazyLock<Book> = LazyLock::new(|| {
    Book::parse(include_str!(
        "../../../../../assets/presentation/weapons.json"
    ))
    .expect("bundled weapon presentation profiles")
});

/// The presentation profile of an authoritative weapon id.
pub(in crate::game) fn for_weapon(weapon_id: u8) -> &'static Profile {
    WEAPONS.get(crate::game::mount_profile::weapon_profile(weapon_id).key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_has_a_valid_profile_and_no_profile_is_unused() {
        for weapon in crate::game::mount_profile::WEAPONS {
            assert!(
                WEAPONS.profiles.iter().any(|p| p.key == weapon.key),
                "{} has no presentation profile",
                weapon.key
            );
        }
        assert_eq!(
            WEAPONS.profiles.len(),
            crate::game::mount_profile::WEAPONS.len()
        );
        // ART-015-I05: every choreography returns to the ready pose and leaves no component moved.
        for profile in &WEAPONS.profiles {
            let last = profile.reload.weapon.last().expect("reload weapon keys");
            assert_eq!(last.t, 1.0, "{}", profile.key);
            assert!(last.offset.length() < 1e-6 && last.turn.length() < 1e-6);
            for (_, knots) in &profile.reload.components {
                assert_eq!(knots.last().unwrap()[1], 0.0, "{}", profile.key);
            }
        }
    }

    #[test]
    fn rejects_unknown_poses_joints_markers_and_disordered_keys() {
        let text = include_str!("../../../../../assets/presentation/weapons.json");
        assert!(Book::parse(text).is_ok());
        assert!(Book::parse(&text.replace("\"BowGrip\"", "\"Claw\"")).is_err());
        assert!(Book::parse(&text.replace("\"flint_hammer\"", "\"trigger\"")).is_err());
        assert!(Book::parse(&text.replace("[\"cock\", 0.84]", "[\"bang\", 0.84]")).is_err());
        assert!(
            Book::parse(&text.replace(
                "\"t\": 0.74, \"offset\": [0.01, -0.08, -0.02]",
                "\"t\": 0.04, \"offset\": [0.01, -0.08, -0.02]"
            ))
            .is_err()
        );
    }

    #[test]
    fn a_joint_override_replaces_only_that_joints_family_travel() {
        // ART-015: a weapon's own travel (the musket's longer ramrod) wins; the rest is inherited.
        let joints = &WEAPONS.get("mosquete-cacador-alfa").joints;
        let travel = |name: &str| {
            let index = joint_index(name).expect("known joint");
            let found: Vec<_> = joints.iter().filter(|(i, _)| *i == index).collect();
            assert_eq!(found.len(), 1, "{name} must appear exactly once");
            found[0].1
        };
        assert!(matches!(travel("ramrod"), JointMotion::Translate(v) if (v.z - 0.69).abs() < 1e-6));
        assert!(matches!(travel("flint_hammer"), JointMotion::Rotate { .. }));
        assert!(matches!(
            travel("flint_frizzen"),
            JointMotion::Rotate { .. }
        ));
    }

    #[test]
    fn a_palm_frame_maps_its_normal_and_fingers_exactly() {
        let rotation = palm_rotation(Vec3::X, Vec3::new(0.0, -0.3, 0.95));
        assert!((rotation * Vec3::Y).abs_diff_eq(Vec3::X, 1e-5));
        assert!((rotation * Vec3::Z).dot(Vec3::new(0.0, -0.3, 0.95).normalize()) > 0.999);
    }
}
