//! Weapon presentation profiles (ART-015): how each ranged weapon is held, aimed, fired and
//! reloaded, read from `assets/presentation/weapons.json` by the weapon's stable key.
//!
//! A weapon names a family (`long`, `sidearm`, `crossbow`, `bow`) and may override any of its
//! values: the weapon's `overrides` object is merged into the family's, key by key, an array
//! replacing the family's whole. Code never branches on a weapon ordinal: a new weapon is a new
//! entry here plus its asset (ART-015 "Objective and scope").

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

/// A palm frame (ART-015 V2) the weapon offers a hand. Its orientation is always the profile's,
/// authored against the arm's anatomy; the asset's palm socket, where the file has one, gives
/// only its point.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct PalmFrame {
    /// Asset-frame point, or `None` to start at the named legacy socket.
    pub at: Option<Vec3>,
    pub socket: Option<&'static str>,
    pub rotation: Quat,
    /// The articulated joint whose travel the palm rides (the draw hand on a bowstring).
    pub follow: Option<usize>,
    /// How the hand may turn round what it holds, if it may.
    pub grip: Option<GripFrame>,
}

/// A grip a hand may turn round (ART-015 V2): a stock's wrist, a forend or a bow's handle is a
/// cylinder, so a real hand keeps contact anywhere round its axis and the arm chooses where, within
/// `roll` of the authored palm, to keep its wrist comfortable.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct GripFrame {
    /// The cylinder's axis (asset frame, unit).
    pub axis: Vec3,
    /// Its radius: the axis runs this far beyond the palm along the palm's normal (meters).
    pub radius: f32,
    /// Roll either side of the authored palm (radians, min ≤ 0 ≤ max).
    pub roll: (f32, f32),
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
    /// The palm frame in the reference's own frame (the weapon's, or the body socket's). `None`
    /// keeps the resting support grip's frame on the weapon and the arm's own hand on the body.
    pub rotation: Option<Quat>,
    /// The hand holds or presses its reference here, so its fingers close only once the palm
    /// has arrived; a key without contact is a hand travelling through the air.
    pub contact: bool,
    /// The articulated joint whose travel the reference rides (a drawn string), by index.
    pub follow: Option<usize>,
    /// The hand keeps its hold on the way here from the previous key (a string drawn back to
    /// its latch), so it neither rides the transfer arc nor lets go.
    pub slide: bool,
}

/// The body point a weapon's ready pose hangs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum ReadyFrom {
    /// The primary shoulder joint, the offset in the chest's frame (a stock in the shoulder).
    Shoulder,
    /// The head, the offset in the aim basis (a bowstring at the anchor under the eye).
    Head,
}

/// Where the weapon sits at ready: `point` of the weapon (asset frame, the primary palm when
/// absent) placed at `at` from the `from` body point.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Ready {
    pub from: ReadyFrom,
    pub at: Vec3,
    pub point: Option<Vec3>,
}

/// The torso's share of a weapon pose (ART-015 V2): the chest turns toward the weapon side, the
/// neck gives the face back to the aim, and the head may nod toward the weapon.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct Stance {
    /// Chest yaw (radians, positive turns left), bounded by the trunk's twist budget.
    pub twist: f32,
    /// Share of the twist the neck turns back.
    pub head: f32,
    /// Head pitch down toward the weapon (radians).
    pub nod: f32,
}

/// A stock the cheek rests on (ART-015 V2): the neck bends, within `max`, to bring the primary
/// side's cheek to `at` on the comb (asset frame), so the eye comes down behind the sights.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Cheek {
    pub at: Vec3,
    /// The most the neck bends for it (radians).
    pub max: f32,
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
    /// The carrying hand's own keys (ART-015 V2), when a choreography takes it off its grip: a
    /// muzzle-loader's hand fetching, pouring and ramming while the other hand holds the barrel.
    /// Empty keeps it on its grip throughout.
    pub primary: Vec<HandKey>,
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
    pub ready: Ready,
    pub stance: Stance,
    pub cheek: Option<Cheek>,
    pub roll: f32,
    pub primary_elbow: Vec3,
    pub support_elbow: Vec3,
    pub grip_primary: HandPose,
    pub grip_fire: HandPose,
    pub grip_support: HandPose,
    pub palm_primary: PalmFrame,
    pub palm_support: PalmFrame,
    pub stow: (Vec3, Vec3, f32),
    /// Where the weapon rests in its carrying hand while its holder does not use it, seated and
    /// standing.
    pub rest: Rest,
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

/// A rest carry (rest poses): the weapon's primary palm at `offset` in the frame of the holder's
/// `at` body socket (or `pelvis`: the pelvis joint in the chest's frame), the weapon turned by
/// `rotation` in that frame.
#[derive(Clone, Debug)]
pub(in crate::game) struct RestCarry {
    pub at: String,
    pub offset: Vec3,
    pub rotation: Quat,
}

/// Where the hand that does not carry the weapon goes while it rests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) enum RestSupport {
    /// On the saddle horn (seated).
    #[default]
    Horn,
    /// On the weapon's support grip: a two-handed carry.
    Weapon,
    /// Left to the clip.
    Free,
}

/// The discreet motion a rest carry keeps (meters): the carrying hand lifts with each breath, and
/// at a walk sways across, bobs and swings with the stride by `step` (lateral, vertical,
/// forward); a run bobs more and swings less.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Sway {
    pub breath: f32,
    pub step: Vec3,
}

impl Default for Sway {
    fn default() -> Self {
        Self {
            breath: 0.006,
            step: Vec3::new(0.01, 0.008, 0.012),
        }
    }
}

/// One way of resting (seated or standing): where the other hand goes, the carry at rest, at a
/// walk and at a run (each falling back to the slower one), its sway, and where the carrying and
/// support elbows point (unit poles in the chest's frame: +X left, +Y up the spine, +Z forward;
/// without one the carrying elbow keeps the clip's bend and the support elbow the aim's).
#[derive(Clone, Debug)]
pub(in crate::game) struct RestMode {
    pub support: RestSupport,
    pub idle: RestCarry,
    pub walk: Option<RestCarry>,
    pub run: Option<RestCarry>,
    pub sway: Sway,
    pub elbow: Option<Vec3>,
    pub support_elbow: Option<Vec3>,
}

impl RestMode {
    /// The carries for rest, walk and run, each slower one standing in for a missing faster one.
    pub(in crate::game) fn carries(&self) -> [&RestCarry; 3] {
        let walk = self.walk.as_ref().unwrap_or(&self.idle);
        [&self.idle, walk, self.run.as_ref().unwrap_or(walk)]
    }
}

/// A weapon's rest poses: seated on a mount and standing. Without one the weapon rests where the
/// clip's hand holds it.
#[derive(Clone, Debug, Default)]
pub(in crate::game) struct Rest {
    pub mounted: Option<RestMode>,
    pub standing: Option<RestMode>,
}

impl Rest {
    pub(in crate::game) fn mode(&self, mounted: bool) -> Option<&RestMode> {
        if mounted {
            self.mounted.as_ref()
        } else {
            self.standing.as_ref()
        }
    }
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
#[serde(deny_unknown_fields)]
struct RawFrame {
    at: serde_json::Value,
    normal: [f32; 3],
    fingers: [f32; 3],
    #[serde(default)]
    follow: Option<String>,
    #[serde(default)]
    grip: Option<RawGripFrame>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct RawGripFrame {
    axis: [f32; 3],
    radius: f32,
    /// Degrees either side.
    roll: [f32; 2],
}

fn grip_frame(raw: RawGripFrame) -> Result<GripFrame, String> {
    let [min, max] = raw.roll;
    if !(min <= 0.0 && max >= 0.0 && max - min <= 180.0) || !(0.0..0.1).contains(&raw.radius) {
        return Err(
            "a grip rolls through 0 by at most 180 degrees round a radius under 0.1 m".to_owned(),
        );
    }
    Ok(GripFrame {
        axis: Vec3::from_array(raw.axis).normalize_or(Vec3::Z),
        radius: raw.radius,
        roll: (min.to_radians(), max.to_radians()),
    })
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

/// A rest carry: the weapon's bore (+Z) turned onto `direction`, then rolled `roll` degrees
/// about it, as `stow` turns it on the back.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCarry {
    at: String,
    offset: [f32; 3],
    direction: [f32; 3],
    #[serde(default)]
    roll: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSway {
    breath: f32,
    step: [f32; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRestMode {
    support: Option<String>,
    idle: RawCarry,
    walk: Option<RawCarry>,
    run: Option<RawCarry>,
    sway: Option<RawSway>,
    elbow: Option<[f32; 3]>,
    support_elbow: Option<[f32; 3]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRest {
    mounted: Option<RawRestMode>,
    standing: Option<RawRestMode>,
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
#[serde(deny_unknown_fields)]
struct RawHandKey {
    t: f32,
    at: String,
    #[serde(default)]
    offset: [f32; 3],
    pose: String,
    #[serde(default)]
    normal: Option<[f32; 3]>,
    #[serde(default)]
    fingers: Option<[f32; 3]>,
    #[serde(default)]
    contact: Option<bool>,
    #[serde(default)]
    follow: Option<String>,
    #[serde(default)]
    slide: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReady {
    from: String,
    at: [f32; 3],
    #[serde(default)]
    point: Option<[f32; 3]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStance {
    twist: f32,
    head: f32,
    #[serde(default)]
    nod: f32,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct RawCheek {
    at: [f32; 3],
    /// Degrees.
    max: f32,
}

#[derive(Deserialize)]
struct RawTimeline {
    #[serde(default)]
    recoil: Option<RawRecoil>,
    #[serde(default)]
    clip_weight: Option<f32>,
    weapon: Vec<RawWeaponKey>,
    support: Vec<RawHandKey>,
    #[serde(default)]
    primary: Vec<RawHandKey>,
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
#[serde(deny_unknown_fields)]
struct RawFamily {
    primary_hand: String,
    third_person_pose: bool,
    ready: RawReady,
    stance: RawStance,
    #[serde(default)]
    cheek: Option<RawCheek>,
    roll: f32,
    primary_elbow: [f32; 3],
    support_elbow: [f32; 3],
    grip: RawGrip,
    palms: RawPalms,
    stow: RawStow,
    #[serde(default)]
    rest: Option<RawRest>,
    joints: BTreeMap<String, RawJoint>,
    aim: RawAim,
    fire: RawTimeline,
    reload: RawTimeline,
    voice_reload_start: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeapon {
    family: String,
    /// Any family value, merged key by key into the family's.
    #[serde(default)]
    overrides: serde_json::Value,
}

#[derive(Deserialize)]
struct RawBook {
    schema_version: u32,
    families: BTreeMap<String, serde_json::Value>,
    weapons: BTreeMap<String, RawWeapon>,
}

/// `overrides` merged into `base`: objects key by key, anything else replaced.
fn merged(mut base: serde_json::Value, overrides: &serde_json::Value) -> serde_json::Value {
    if let (Some(into), Some(from)) = (base.as_object_mut(), overrides.as_object()) {
        for (key, value) in from {
            let slot = into.entry(key.clone()).or_insert(serde_json::Value::Null);
            *slot = merged(slot.take(), value);
        }
        return base;
    }
    if overrides.is_null() {
        base
    } else {
        overrides.clone()
    }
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

fn frame(raw: &RawFrame) -> Result<PalmFrame, String> {
    let (at, socket) = match &raw.at {
        serde_json::Value::Array(_) => {
            let at: [f32; 3] = serde_json::from_value(raw.at.clone()).map_err(|e| e.to_string())?;
            (Some(Vec3::from_array(at)), None)
        }
        serde_json::Value::String(name) => (None, Some(socket_name(name)?)),
        _ => return Err("a palm `at` is a point or a socket key".to_owned()),
    };
    Ok(PalmFrame {
        at,
        socket,
        rotation: palm_rotation(Vec3::from_array(raw.normal), Vec3::from_array(raw.fingers)),
        follow: raw.follow.as_deref().map(joint_index).transpose()?,
        grip: raw.grip.map(grip_frame).transpose()?,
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

/// A key's pose: a named hand pose, or `grip` for the pose this hand holds the weapon with, so a
/// family's choreography starts and ends on each weapon's own grip.
fn key_pose(name: &str, grip: &str) -> Result<HandPose, String> {
    pose(if name == "grip" { grip } else { name })
}

fn hand_keys(raw: &[RawHandKey], grip: &str) -> Result<Vec<HandKey>, String> {
    let mut keys = Vec::new();
    for key in raw {
        let rotation = match (key.normal, key.fingers) {
            (Some(normal), Some(fingers)) => Some(palm_rotation(
                Vec3::from_array(normal),
                Vec3::from_array(fingers),
            )),
            (None, None) => None,
            _ => {
                return Err(format!(
                    "{}: a key frame needs both normal and fingers",
                    key.at
                ));
            }
        };
        keys.push(HandKey {
            t: key.t,
            at: key.at.clone(),
            offset: Vec3::from_array(key.offset),
            pose: key_pose(&key.pose, grip)?,
            rotation,
            contact: key.contact.unwrap_or(!key.at.starts_with("body.")),
            follow: key.follow.as_deref().map(joint_index).transpose()?,
            slide: key.slide,
        });
    }
    let times: Vec<f32> = keys.iter().map(|k| k.t).collect();
    if !ordered(&times) {
        return Err("hand keys must be ordered inside 0..1".to_owned());
    }
    Ok(keys)
}

fn timeline(raw: &RawTimeline, grip: &RawGrip) -> Result<Timeline, String> {
    let weapon: Vec<WeaponKey> = raw
        .weapon
        .iter()
        .map(|k| WeaponKey {
            t: k.t,
            offset: Vec3::from_array(k.offset),
            turn: Vec3::from_array(k.turn) * std::f32::consts::PI / 180.0,
        })
        .collect();
    let support = hand_keys(&raw.support, &grip.support)?;
    let primary = hand_keys(&raw.primary, &grip.primary)?;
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
        primary,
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

fn carry(raw: &RawCarry) -> Result<RestCarry, String> {
    let direction = Vec3::from_array(raw.direction);
    if direction.length_squared() < 1e-6 {
        return Err("a rest carry needs a direction".to_owned());
    }
    Ok(RestCarry {
        at: raw.at.clone(),
        offset: Vec3::from_array(raw.offset),
        rotation: Quat::from_rotation_arc(Vec3::Z, direction.normalize())
            * Quat::from_rotation_z(raw.roll.to_radians()),
    })
}

fn rest_mode(raw: &RawRestMode, mounted: bool) -> Result<RestMode, String> {
    let support = match raw.support.as_deref() {
        None if mounted => RestSupport::Horn,
        None => RestSupport::Free,
        Some("horn") if mounted => RestSupport::Horn,
        Some("weapon") => RestSupport::Weapon,
        Some("free") => RestSupport::Free,
        Some(other) => return Err(format!("unknown rest support {other}")),
    };
    let sway = raw.sway.as_ref().map_or_else(Sway::default, |s| Sway {
        breath: s.breath.clamp(0.0, 0.02),
        step: Vec3::from_array(s.step).clamp(Vec3::ZERO, Vec3::splat(0.04)),
    });
    Ok(RestMode {
        support,
        idle: carry(&raw.idle)?,
        walk: raw.walk.as_ref().map(carry).transpose()?,
        run: raw.run.as_ref().map(carry).transpose()?,
        sway,
        elbow: raw.elbow.map(pole).transpose()?,
        support_elbow: raw.support_elbow.map(pole).transpose()?,
    })
}

/// An elbow pole: any nonzero direction, kept as a unit vector.
fn pole(raw: [f32; 3]) -> Result<Vec3, String> {
    Vec3::from_array(raw)
        .try_normalize()
        .ok_or_else(|| "a rest elbow pole needs a direction".to_owned())
}

fn rest(raw: Option<&RawRest>) -> Result<Rest, String> {
    let Some(raw) = raw else {
        return Ok(Rest::default());
    };
    Ok(Rest {
        mounted: raw
            .mounted
            .as_ref()
            .map(|m| rest_mode(m, true))
            .transpose()?,
        standing: raw
            .standing
            .as_ref()
            .map(|m| rest_mode(m, false))
            .transpose()?,
    })
}

fn stow(raw: RawStow) -> (Vec3, Vec3, f32) {
    (
        Vec3::from_array(raw.offset),
        Vec3::from_array(raw.direction),
        raw.roll,
    )
}

fn ready(raw: &RawReady) -> Result<Ready, String> {
    let from = match raw.from.as_str() {
        "shoulder" => ReadyFrom::Shoulder,
        "head" => ReadyFrom::Head,
        other => return Err(format!("unknown ready origin {other}")),
    };
    Ok(Ready {
        from,
        at: Vec3::from_array(raw.at),
        point: raw.point.map(Vec3::from_array),
    })
}

fn resolve(key: &str, family: &RawFamily) -> Result<Profile, String> {
    let primary = match family.primary_hand.as_str() {
        "left" => Side::Left,
        "right" => Side::Right,
        other => return Err(format!("{key}: unknown primary hand {other}")),
    };
    let mut joints = Vec::new();
    for (name, raw) in &family.joints {
        joints.push(joint_motion(name, raw)?);
    }
    let mut aim_components = Vec::new();
    for (name, value) in &family.aim.components {
        aim_components.push((joint_index(name)?, value.clamp(0.0, 1.0)));
    }
    let fire_recoil = family
        .fire
        .recoil
        .ok_or_else(|| format!("{key}: fire needs a recoil"))?;
    let reload =
        timeline(&family.reload, &family.grip).map_err(|e| format!("{key} reload: {e}"))?;
    let fire = timeline(&family.fire, &family.grip).map_err(|e| format!("{key} fire: {e}"))?;
    Ok(Profile {
        key: key.to_owned(),
        primary,
        third_person_pose: family.third_person_pose,
        ready: ready(&family.ready).map_err(|e| format!("{key}: {e}"))?,
        stance: Stance {
            twist: family.stance.twist.to_radians(),
            head: family.stance.head.clamp(0.0, 1.0),
            nod: family.stance.nod.to_radians(),
        },
        cheek: family.cheek.map(|c| Cheek {
            at: Vec3::from_array(c.at),
            max: c.max.clamp(0.0, 40.0).to_radians(),
        }),
        roll: family.roll.to_radians(),
        primary_elbow: Vec3::from_array(family.primary_elbow),
        support_elbow: Vec3::from_array(family.support_elbow),
        grip_primary: pose(&family.grip.primary)?,
        grip_fire: pose(&family.grip.fire)?,
        grip_support: pose(&family.grip.support)?,
        palm_primary: frame(&family.palms.primary)?,
        palm_support: frame(&family.palms.support)?,
        stow: stow(family.stow),
        rest: rest(family.rest.as_ref()).map_err(|e| format!("{key}: {e}"))?,
        joints,
        aim_settle_s: family.aim.settle_s.max(0.01),
        aim_components,
        recoil: recoil(fire_recoil),
        fire,
        reload,
        reload_clip_weight: family.reload.clip_weight.unwrap_or(1.0).clamp(0.0, 1.0),
        voice_reload_start: family.voice_reload_start,
    })
}

pub(in crate::game) struct Book {
    pub profiles: Vec<Profile>,
}

impl Book {
    fn parse(text: &str) -> Result<Self, String> {
        let raw: RawBook = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if raw.schema_version != 2 {
            return Err("weapons.json schema_version must be 2".to_owned());
        }
        let mut profiles = Vec::new();
        for (key, weapon) in &raw.weapons {
            let family = raw
                .families
                .get(&weapon.family)
                .ok_or_else(|| format!("{key}: unknown family {}", weapon.family))?;
            let family: RawFamily =
                serde_json::from_value(merged(family.clone(), &weapon.overrides))
                    .map_err(|error| format!("{key}: {error}"))?;
            profiles.push(resolve(key, &family)?);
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
    let bundled = include_str!("../../../../../assets/presentation/weapons.json");
    let text = super::authoring_override("weapons.json").unwrap_or_else(|| bundled.to_owned());
    Book::parse(&text).expect("weapon presentation profiles")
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
            // A carrying hand taken off its grip starts and ends the choreography holding it.
            for keys in [&profile.reload.primary, &profile.fire.primary] {
                for key in [keys.first(), keys.last()].into_iter().flatten() {
                    assert!(key.at == "hand_primary" && key.rotation.is_none() && key.contact);
                }
            }
        }
    }

    #[test]
    fn rejects_unknown_poses_joints_markers_and_disordered_keys() {
        let text = include_str!("../../../../../assets/presentation/weapons.json");
        assert!(Book::parse(text).is_ok());
        assert!(Book::parse(&text.replace("\"BowStringGrip\"", "\"Claw\"")).is_err());
        assert!(Book::parse(&text.replace("\"flint_hammer\"", "\"trigger\"")).is_err());
        assert!(Book::parse(&text.replace("[\"cock\", 0.84]", "[\"bang\", 0.84]")).is_err());
        assert!(
            Book::parse(&text.replace(
                "\"t\": 0.86, \"offset\": [0.07, -0.3, 0.02]",
                "\"t\": 0.04, \"offset\": [0.07, -0.3, 0.02]"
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

    /// The weapon's family as `weapons.json` names it.
    fn family_of(key: &str) -> String {
        let text = include_str!("../../../../../assets/presentation/weapons.json");
        let raw: serde_json::Value = serde_json::from_str(text).unwrap();
        raw["weapons"][key]["family"].as_str().unwrap().to_owned()
    }

    #[test]
    fn every_weapon_rests_its_own_way_seated_and_standing() {
        // Rest poses: each weapon has its own seated and standing rest, shaped by its family; no
        // generic pose shared by every weapon. Carries in the `pelvis` frame (+X left, +Y up the
        // spine, +Z forward) are checked against the explorer's head, ~0.6 m above the pelvis.
        const HEAD: Vec3 = Vec3::new(0.0, 0.6, 0.03);
        let bore = |carry: &RestCarry| carry.rotation * Vec3::Z;
        // How far the bore's line, from the palm on, passes from the face.
        let face_gap = |carry: &RestCarry| {
            let along = (HEAD - carry.offset).dot(bore(carry)).clamp(0.0, 1.2);
            (carry.offset + bore(carry) * along).distance(HEAD)
        };
        // A two-handed carry on foot is a low port: the muzzle across to the left, ahead and a
        // little raised, so the stock drops under the carrying forearm instead of rising
        // through it, and the muzzle line keeps clear of the face.
        let low_port = |key: &str, mode: &RestMode| {
            for carry in mode.carries() {
                let b = bore(carry);
                assert!(
                    b.x > 0.5 && b.z > 0.3 && b.y > 0.05 && b.y < 0.45,
                    "{key}: {b}"
                );
                assert!(face_gap(carry) > 0.3, "{key}: muzzle line near the face");
            }
        };
        let mut standing_idles: Vec<(&str, Vec3, Vec3)> = Vec::new();
        for profile in &WEAPONS.profiles {
            let key = profile.key.as_str();
            let seated = profile.rest.mode(true).expect("a seated rest");
            let standing = profile.rest.mode(false).expect("a standing rest");
            assert_eq!(seated.support, RestSupport::Horn, "{key}");
            let (s, t) = (&seated.idle, &standing.idle);
            assert!(
                s.at != t.at
                    || s.offset.distance(t.offset) > 0.1
                    || bore(s).angle_between(bore(t)) > 0.5,
                "{key}: seated and standing rests must differ"
            );
            for (other, offset, direction) in &standing_idles {
                assert!(
                    offset.distance(t.offset) > 0.01 || direction.angle_between(bore(t)) > 0.05,
                    "{key} rests exactly as {other}"
                );
            }
            standing_idles.push((key, t.offset, bore(t)));
            match family_of(key).as_str() {
                "bow" => {
                    // Lowered beside the thigh, out from the trunk, limbs near upright.
                    assert_eq!(standing.support, RestSupport::Free, "{key}");
                    for carry in standing.carries() {
                        assert!(carry.offset.y < 0.05 && carry.offset.x > 0.2, "{key}");
                        assert!((carry.rotation * Vec3::Y).y > 0.75, "{key}");
                    }
                }
                "crossbow" => {
                    // Held by both hands standing at a low port; seated it rests on the right
                    // thigh, prod pointing out of the body and down.
                    assert_eq!(standing.support, RestSupport::Weapon, "{key}");
                    low_port(key, standing);
                    assert!(bore(s).x < -0.3 && bore(s).y < 0.0, "{key}");
                }
                "long" => {
                    // Both hands standing at a low port; seated the muzzle stands up clear of
                    // the face and the mount's neck (ahead and below).
                    assert_eq!(standing.support, RestSupport::Weapon, "{key}");
                    low_port(key, standing);
                    for carry in seated.carries() {
                        assert!(bore(carry).y > 0.75, "{key}");
                        let gap = face_gap(carry);
                        assert!(gap > 0.3, "{key}: muzzle line {gap} m from the face");
                    }
                }
                "sidearm" => {
                    // One hand at the side, muzzle to the ground.
                    assert_eq!(standing.support, RestSupport::Free, "{key}");
                    assert!(t.offset.x < -0.2 && bore(t).y < -0.4, "{key}");
                }
                other => panic!("{key}: unknown family {other}"),
            }
        }
    }
}
