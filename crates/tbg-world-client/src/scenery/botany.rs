//! Declarative vegetation metadata read from glTF material extras (ENV03).
//!
//! The Asset Factory labels every vegetation material with the botanical parts it holds
//! (`tbg_parts`), its wind behaviour (`tbg_wind`) and, for woody materials of tall plants,
//! the main trunk size (`tbg_trunk_radius_m`, `tbg_trunk_height_m`). The client decides camera
//! fading and sway from these labels only, never from a species name or an alpha mode.

use bevy::prelude::*;
use serde::Deserialize;

/// One botanical part class. Roots, the main trunk and structural branches are rigid
/// structure; the rest is canopy that may clear the chase camera's view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Roots,
    MainTrunk,
    StructuralBranches,
    SecondaryBranches,
    Twigs,
    Foliage,
}

impl Part {
    fn parse(label: &str) -> Option<Self> {
        Some(match label.trim() {
            "roots" => Self::Roots,
            "main_trunk" => Self::MainTrunk,
            "structural_branches" => Self::StructuralBranches,
            "secondary_branches" => Self::SecondaryBranches,
            "twigs" => Self::Twigs,
            "foliage" => Self::Foliage,
            _ => return None,
        })
    }

    const fn structural(self) -> bool {
        matches!(
            self,
            Self::Roots | Self::MainTrunk | Self::StructuralBranches
        )
    }
}

/// How a plant sways. Amplitudes and rates live in the wind shader parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Wind {
    Tree,
    Conifer,
    Palm,
    Shrub,
    Fern,
    Horsetail,
    Grass,
    Groundcover,
    Aquatic,
    Rigid,
}

impl Wind {
    fn parse(label: &str) -> Option<Self> {
        Some(match label.trim() {
            "tree" => Self::Tree,
            "conifer" => Self::Conifer,
            "palm" | "cycad" | "tree_fern" => Self::Palm,
            "shrub" => Self::Shrub,
            "fern" => Self::Fern,
            "horsetail" | "reed" => Self::Horsetail,
            "grass" => Self::Grass,
            "groundcover" => Self::Groundcover,
            "aquatic" => Self::Aquatic,
            "rigid" => Self::Rigid,
            _ => return None,
        })
    }

    /// `flex`: crown sway (x, z) in metres at full bend weight, and the height ramp used by
    /// meshes without a wind weight channel. `motion`: gust Hz, flutter metres, flutter Hz,
    /// ripple share. Big trees sway slowly, grasses ripple fast, aquatic plants barely move.
    pub(crate) fn shader_parameters(self) -> Option<(Vec4, Vec4)> {
        let (sway, ramp, motion) = match self {
            Self::Rigid => return None,
            Self::Tree => (0.16, (3.0, 7.3), Vec4::new(0.17, 0.030, 2.1, 0.30)),
            Self::Conifer => (0.12, (3.0, 7.3), Vec4::new(0.15, 0.016, 1.7, 0.22)),
            Self::Palm => (0.10, (0.48, 1.8), Vec4::new(0.21, 0.050, 1.3, 0.35)),
            Self::Shrub => (0.06, (0.30, 1.2), Vec4::new(0.33, 0.026, 2.6, 0.45)),
            Self::Fern => (0.05, (0.05, 0.6), Vec4::new(0.38, 0.040, 1.5, 0.40)),
            Self::Horsetail => (0.06, (0.10, 0.9), Vec4::new(0.47, 0.020, 2.0, 0.50)),
            Self::Grass => (0.05, (0.025, 0.6), Vec4::new(0.66, 0.020, 3.1, 0.60)),
            Self::Groundcover => (0.015, (0.0, 0.3), Vec4::new(0.45, 0.008, 2.4, 0.40)),
            Self::Aquatic => (0.02, (0.0, 0.5), Vec4::new(0.11, 0.010, 0.8, 0.25)),
        };
        // The prevailing breeze leans towards +x with a quarter of the push on z.
        Some((Vec4::new(sway * 0.58, sway * 0.32, ramp.0, ramp.1), motion))
    }
}

/// What one material of a vegetation model declares.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Label {
    /// Canopy that may fade: every listed part is canopy. A material without parts never fades.
    pub(crate) canopy: bool,
    /// Rigid structure: roots, main trunk or structural branches are listed.
    pub(crate) woody: bool,
    pub(crate) wind: Option<Wind>,
    /// Main trunk radius and the height where it enters the crown, at scale 1.
    pub(crate) trunk: Option<(f32, f32)>,
}

#[derive(Deserialize)]
struct Extras {
    #[serde(default)]
    tbg_parts: Option<String>,
    #[serde(default)]
    tbg_wind: Option<String>,
    #[serde(default)]
    tbg_trunk_radius_m: Option<f32>,
    #[serde(default)]
    tbg_trunk_height_m: Option<f32>,
}

impl Label {
    /// Read the labels of a material's glTF extras. Unknown or missing labels stay neutral:
    /// unclassified geometry never fades and keeps the caller's default sway.
    pub(crate) fn from_extras(json: Option<&str>) -> Self {
        let Some(extras) = json.and_then(|text| serde_json::from_str::<Extras>(text).ok()) else {
            return Self::default();
        };
        let parts: Vec<Part> = extras
            .tbg_parts
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .filter_map(Part::parse)
            .collect();
        let woody = parts.iter().any(|part| part.structural());
        let trunk = extras
            .tbg_trunk_radius_m
            .zip(extras.tbg_trunk_height_m)
            .filter(|(radius, height)| {
                radius.is_finite() && height.is_finite() && *radius > 0.0 && *height > 0.0
            });
        Self {
            canopy: !parts.is_empty() && !woody,
            woody,
            wind: extras.tbg_wind.as_deref().and_then(Wind::parse),
            trunk: trunk.filter(|_| woody),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_never_fades_and_unlabelled_parts_stay_put() {
        let canopy = Label::from_extras(Some(
            r#"{"tbg_parts":"secondary_branches,twigs,foliage","tbg_wind":"tree"}"#,
        ));
        assert!(canopy.canopy && !canopy.woody && canopy.wind == Some(Wind::Tree));
        let wood = Label::from_extras(Some(
            r#"{"tbg_parts":"roots,main_trunk,structural_branches","tbg_wind":"tree","tbg_trunk_radius_m":0.3,"tbg_trunk_height_m":4.5}"#,
        ));
        assert!(!wood.canopy && wood.woody && wood.trunk == Some((0.3, 4.5)));
        // A material mixing wood and leaves is structure: it must never vanish.
        let mixed = Label::from_extras(Some(r#"{"tbg_parts":"main_trunk,foliage"}"#));
        assert!(!mixed.canopy && mixed.woody);
        assert_eq!(Label::from_extras(None), Label::default());
        assert_eq!(Label::from_extras(Some("not json")), Label::default());
        assert!(!Label::from_extras(Some(r#"{"tbg_parts":"bark"}"#)).canopy);
    }
}
