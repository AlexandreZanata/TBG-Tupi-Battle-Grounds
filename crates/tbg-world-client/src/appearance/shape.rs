//! Maps a recipe's sliders to sparse target weights and skeleton structure (ADR-0047 §2–3).

use tbg_world_core::{
    BodyFrame, CharacterAppearance,
    appearance::{BODY_SLIDER_NAMES, FACE_SLIDER_NAMES, SLIDER_NEUTRAL},
};

use super::catalog::AppearanceCatalog;
use super::sidecar::Sidecar;

/// Height and leg length are skeleton changes, not targets.
const STRUCTURAL: [&str; 2] = ["height", "leg_ratio"];
/// Leg length at `leg_ratio` 0 and 100, relative to the canonical legs.
const LEG_RATIO_RANGE: f32 = 0.06;
/// The bulk sliders share one budget so their extremes never stack into a caricature.
const BULK: [&str; 3] = ["body.mass+", "body.fat+", "body.muscle+"];
const BULK_BUDGET: f32 = 1.6;
/// Fat and belly both fill the abdomen; together they stop at this sum.
const ABDOMEN: [&str; 2] = ["body.fat+", "body.belly+"];
const ABDOMEN_BUDGET: f32 = 1.5;
/// The neck carries the trunk's bulk: a heavy or strong torso on the canonical neck reads as a head
/// set on the body, with a step at the trapezius. Neck weight each bulk target adds on top of the
/// neck slider, before the neck is clamped to [`NECK_RANGE`]. Slight trunks keep the slider's neck:
/// `neck-` lifts the body's hidden top through the jaw (ART-016 limitations).
const NECK_FOLLOWS: [(&str, f32); 3] = [
    ("body.mass+", 0.45),
    ("body.fat+", 0.55),
    ("body.muscle+", 0.30),
];
const NECK_RANGE: (f32, f32) = (-1.0, 1.3);

/// One weighted sidecar target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weight {
    pub target: usize,
    pub weight: f32,
}

/// Everything a look needs from its recipe, independent of the LOD.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub weights: Vec<Weight>,
    /// Standing height in metres.
    pub height_m: f32,
    /// Thigh and shin length factor.
    pub leg_ratio: f32,
}

fn signed(value: u8) -> f32 {
    (f32::from(value) - f32::from(SLIDER_NEUTRAL)) / f32::from(SLIDER_NEUTRAL)
}

impl Shape {
    pub fn new(
        recipe: &CharacterAppearance,
        catalog: &AppearanceCatalog,
        sidecar: &Sidecar,
    ) -> Self {
        let mut named: Vec<(String, f32)> = Vec::new();
        if recipe.frame == BodyFrame::Feminine {
            named.push(("body.frame+".into(), 1.0));
        }
        for (name, value) in BODY_SLIDER_NAMES.iter().zip(recipe.body) {
            if !STRUCTURAL.contains(name) {
                push_signed(&mut named, "body", name, signed(value));
            }
        }
        let face = catalog.resolved_face(recipe);
        for (name, value) in FACE_SLIDER_NAMES.iter().zip(face) {
            push_signed(&mut named, "face", name, signed(value));
        }
        harmonize(&mut named, &BULK, BULK_BUDGET);
        harmonize(&mut named, &ABDOMEN, ABDOMEN_BUDGET);
        follow_neck(&mut named);
        let mut weights: Vec<Weight> = named
            .into_iter()
            .filter_map(|(name, weight)| {
                let target = *sidecar.target_index.get(&name)?;
                Some(Weight { target, weight })
            })
            .collect();
        weights.sort_by_key(|weight| weight.target);
        Self {
            weights,
            height_m: f32::from(recipe.height_mm()) / 1000.0,
            leg_ratio: 1.0 + LEG_RATIO_RANGE * signed(recipe.body[12]),
        }
    }
}

fn push_signed(named: &mut Vec<(String, f32)>, group: &str, slider: &str, value: f32) {
    if value.abs() < 1e-4 {
        return;
    }
    let sign = if value > 0.0 { '+' } else { '-' };
    named.push((format!("{group}.{slider}{sign}"), value.abs()));
}

/// Scales a group of positive weights down together when their sum exceeds `budget`, keeping their
/// proportions: many sliders near their limits still give one coherent, plausible body.
fn harmonize(named: &mut [(String, f32)], group: &[&str], budget: f32) {
    let total: f32 = named
        .iter()
        .filter(|(name, _)| group.contains(&name.as_str()))
        .map(|(_, weight)| weight)
        .sum();
    if total <= budget {
        return;
    }
    let scale = budget / total;
    for (name, weight) in named.iter_mut() {
        if group.contains(&name.as_str()) {
            *weight *= scale;
        }
    }
}

/// Adds the bulk's share to the neck slider and keeps one neck target, `+` or `-`.
fn follow_neck(named: &mut Vec<(String, f32)>) {
    let weight = |name: &str| {
        named
            .iter()
            .filter(|(entry, _)| entry == name)
            .map(|(_, weight)| weight)
            .sum::<f32>()
    };
    let gained: f32 = NECK_FOLLOWS
        .iter()
        .map(|(name, share)| weight(name) * share)
        .sum();
    if gained.abs() < 1e-4 {
        return;
    }
    let neck =
        (weight("body.neck+") - weight("body.neck-") + gained).clamp(NECK_RANGE.0, NECK_RANGE.1);
    named.retain(|(name, _)| name != "body.neck+" && name != "body.neck-");
    push_signed(named, "body", "neck", neck);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::catalog::catalog;
    use crate::appearance::sidecar::{Sidecar, tests::build};

    fn sidecar_with(names: &[&str]) -> Sidecar {
        let targets: Vec<_> = names.iter().map(|name| (*name, Vec::new())).collect();
        Sidecar::parse(&build(1, 1, &targets)).unwrap()
    }

    #[test]
    fn adr0047_sliders_select_signed_targets_and_structure() {
        let sidecar = sidecar_with(&["body.frame+", "body.fat+", "body.fat-", "face.width-"]);
        let catalog = catalog();
        let mut recipe = CharacterAppearance::default();
        recipe.frame = BodyFrame::Feminine;
        recipe.body[2] = 100; // fat
        recipe.face[0] = 25; // width, oval shape
        recipe.body[0] = 0;
        recipe.body[12] = 100;
        let shape = Shape::new(&recipe, catalog, &sidecar);
        let weight = |name: &str| {
            let index = sidecar.target_index[name];
            shape
                .weights
                .iter()
                .find(|w| w.target == index)
                .map(|w| w.weight)
        };
        assert_eq!(weight("body.frame+"), Some(1.0));
        assert_eq!(weight("body.fat+"), Some(1.0));
        assert_eq!(weight("body.fat-"), None);
        assert_eq!(weight("face.width-"), Some(0.5));
        assert!((shape.height_m - 1.5).abs() < 1e-6);
        assert!((shape.leg_ratio - 1.06).abs() < 1e-6);
    }

    #[test]
    fn adr0047_bulk_extremes_share_one_budget() {
        let sidecar = sidecar_with(&["body.mass+", "body.fat+", "body.muscle+", "body.belly+"]);
        let mut recipe = CharacterAppearance::default();
        for slider in [1, 2, 3, 6] {
            recipe.body[slider] = 100;
        }
        let shape = Shape::new(&recipe, catalog(), &sidecar);
        let bulk: f32 = shape
            .weights
            .iter()
            .filter(|w| w.target < 3)
            .map(|w| w.weight)
            .sum();
        assert!(bulk <= BULK_BUDGET + 1e-5, "{bulk}");
        let fat = shape.weights.iter().find(|w| w.target == 1).unwrap().weight;
        let belly = shape.weights.iter().find(|w| w.target == 3).unwrap().weight;
        assert!(fat + belly <= ABDOMEN_BUDGET + 1e-5);
    }

    #[test]
    fn heavy_trunks_carry_the_neck_with_them_and_slight_ones_keep_the_slider() {
        let sidecar = sidecar_with(&["body.mass+", "body.fat+", "body.neck+", "body.neck-"]);
        let neck = |recipe: &CharacterAppearance| {
            let shape = Shape::new(recipe, catalog(), &sidecar);
            let signed = |index: usize| {
                shape
                    .weights
                    .iter()
                    .find(|w| w.target == index)
                    .map_or(0.0, |w| w.weight)
            };
            signed(2) - signed(3)
        };
        let mut recipe = CharacterAppearance::default();
        assert_eq!(neck(&recipe), 0.0, "a neutral trunk leaves the neck alone");
        recipe.body[1] = 100; // mass
        recipe.body[2] = 100; // fat
        let heavy = neck(&recipe);
        assert!(heavy > 0.5 && heavy <= NECK_RANGE.1 + 1e-5, "{heavy}");
        recipe.body[11] = 0; // the neck slider still counts
        assert!(neck(&recipe) < heavy);
        let mut slight = CharacterAppearance::default();
        slight.body[1] = 0;
        slight.body[2] = 0;
        assert_eq!(neck(&slight), 0.0);
    }
}
