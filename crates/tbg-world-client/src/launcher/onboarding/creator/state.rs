//! The creator's working state: the draft recipe, its starting preset, the open tab, an optional
//! comparison snapshot and the portrait view. Every edit keeps the draft a valid recipe.

use std::time::{SystemTime, UNIX_EPOCH};

use tbg_world_core::{BodyFrame, CharacterAppearance, appearance::SLIDER_MAX};

use super::{
    edit::{Feature, Slider},
    stage::Stage,
};
use crate::appearance::catalog::catalog;

/// Why the creator runs: a new explorer's onboarding, or the one-time customization ADR-0044
/// grants an existing explorer that still wears a legacy look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::launcher) enum CreatorMode {
    #[default]
    Onboarding,
    LegacyOnce,
}

/// The creator's pages, in the order the primary button walks them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::launcher) enum Tab {
    #[default]
    Body,
    Face,
    Hair,
    Skin,
    Identity,
    Confirm,
}

impl Tab {
    pub(in crate::launcher) const ALL: [Self; 6] = [
        Self::Body,
        Self::Face,
        Self::Hair,
        Self::Skin,
        Self::Identity,
        Self::Confirm,
    ];

    pub(in crate::launcher) fn next(self) -> Option<Self> {
        Self::ALL.get(self as usize + 1).copied()
    }

    pub(in crate::launcher) fn previous(self) -> Option<Self> {
        (self as usize)
            .checked_sub(1)
            .and_then(|index| Self::ALL.get(index))
            .copied()
    }
}

#[derive(Clone, Debug)]
pub(in crate::launcher) struct Creator {
    pub(in crate::launcher) mode: CreatorMode,
    pub(in crate::launcher) tab: Tab,
    pub(in crate::launcher) stage: Stage,
    draft: CharacterAppearance,
    preset: u8,
    snapshot: Option<CharacterAppearance>,
    /// The portrait shows the snapshot instead of the draft.
    before: bool,
    seed: u32,
}

impl Default for Creator {
    fn default() -> Self {
        Self::new(CreatorMode::Onboarding, 0)
    }
}

impl Creator {
    pub(in crate::launcher) fn new(mode: CreatorMode, preset: u8) -> Self {
        let draft = catalog().preset(usize::from(preset));
        Self {
            mode,
            tab: Tab::Body,
            stage: Stage::default(),
            draft,
            preset: draft.preset,
            snapshot: None,
            before: false,
            seed: clock_seed(),
        }
    }

    /// Starts from the preset that reproduces a legacy roster look, so the human picked at
    /// sign-up (or worn so far) carries over.
    pub(in crate::launcher) fn from_legacy_look(mode: CreatorMode, legacy: &str) -> Self {
        let preset = catalog()
            .legacy_preset(legacy)
            .and_then(|index| u8::try_from(index).ok())
            .unwrap_or(0);
        Self::new(mode, preset)
    }

    pub(in crate::launcher) fn recipe(&self) -> &CharacterAppearance {
        &self.draft
    }

    /// What the portrait wears: the draft, or the snapshot while comparing.
    pub(in crate::launcher) fn shown(&self) -> CharacterAppearance {
        match self.snapshot {
            Some(snapshot) if self.before => snapshot,
            _ => self.draft,
        }
    }

    pub(in crate::launcher) fn preset(&self) -> u8 {
        self.preset
    }

    pub(in crate::launcher) fn slider(&self, slider: Slider) -> u8 {
        slider.get(&self.draft)
    }

    pub(in crate::launcher) fn feature(&self, feature: Feature) -> u8 {
        feature.get(&self.draft)
    }

    pub(in crate::launcher) fn set_slider(&mut self, slider: Slider, value: u8) -> bool {
        let mut next = self.draft;
        let Some(slot) = slider.slot(&mut next) else {
            return false;
        };
        *slot = value.min(SLIDER_MAX);
        self.commit(next)
    }

    pub(in crate::launcher) fn step(&mut self, slider: Slider, delta: i16) -> bool {
        let value = (i16::from(self.slider(slider)) + delta).clamp(0, i16::from(SLIDER_MAX));
        self.set_slider(slider, u8::try_from(value).unwrap_or(0))
    }

    /// Selects a catalog entry; an index outside the catalog is refused.
    pub(in crate::launcher) fn pick(&mut self, feature: Feature, value: u8) -> bool {
        let mut next = self.draft;
        *feature.slot(&mut next) = value;
        self.commit(next)
    }

    pub(in crate::launcher) fn set_frame(&mut self, frame: BodyFrame) -> bool {
        self.commit(CharacterAppearance {
            frame,
            ..self.draft
        })
    }

    /// Starts over from another preset; it also becomes the target of [`Self::restore`].
    pub(in crate::launcher) fn choose_preset(&mut self, preset: u8) -> bool {
        if usize::from(preset) >= catalog().presets.len() {
            return false;
        }
        self.preset = preset;
        self.commit(catalog().preset(usize::from(preset)));
        true
    }

    pub(in crate::launcher) fn restore(&mut self) -> bool {
        self.commit(catalog().preset(usize::from(self.preset)))
    }

    /// A plausible random look that keeps the current preset as its provenance.
    pub(in crate::launcher) fn randomize(&mut self) -> bool {
        // Mixing in the press time keeps two launches from replaying the same sequence.
        let mut state = (self.seed ^ clock_seed()) | 1;
        let mut next = catalog().random(|| {
            state = xorshift(state);
            state
        });
        self.seed = state;
        next.preset = self.preset;
        self.commit(next)
    }

    /// The first press keeps a snapshot of the draft; later presses swap the portrait between
    /// the draft and that snapshot.
    pub(in crate::launcher) fn toggle_compare(&mut self) -> bool {
        match self.snapshot {
            None => self.snapshot = Some(self.draft),
            Some(_) => self.before = !self.before,
        }
        true
    }

    pub(in crate::launcher) fn clear_compare(&mut self) -> bool {
        self.snapshot = None;
        self.before = false;
        true
    }

    /// `Some(true)` while the snapshot is shown, `Some(false)` while the draft is, `None`
    /// without a snapshot.
    pub(in crate::launcher) fn comparing(&self) -> Option<bool> {
        self.snapshot.map(|_| self.before)
    }

    /// Accepts only a recipe that validates against the shipped catalog. An edit always shows
    /// the draft again, so the change is visible. Returns whether anything shown changed.
    fn commit(&mut self, next: CharacterAppearance) -> bool {
        if next.validate(&catalog().limits()).is_err() {
            return false;
        }
        let changed = next != self.draft || self.before;
        self.draft = next;
        self.before = false;
        changed
    }
}

fn xorshift(mut x: u32) -> u32 {
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

fn clock_seed() -> u32 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // Truncating the seconds is intended: only the low bits vary between presses.
    (now.subsec_nanos() ^ now.as_secs() as u32) | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0044_creator_edits_round_trip_through_hex_and_validate() {
        let limits = catalog().limits();
        let mut creator = Creator::from_legacy_look(CreatorMode::Onboarding, "relic_scout");
        assert_eq!(creator.preset(), 2);
        assert!(creator.set_slider(Slider::Body(0), 100));
        creator.step(Slider::Face(3), -100);
        creator.step(Slider::Freckles, 10);
        creator.set_slider(Slider::Body(12), 250);
        assert!(creator.pick(Feature::HairStyle, 23));
        assert!(!creator.pick(Feature::HairStyle, 24), "outside the catalog");
        assert!(creator.pick(Feature::Beard, 4));
        assert!(
            !creator.pick(Feature::Beard, 4),
            "no change, nothing to redraw"
        );
        assert!(creator.pick(Feature::Tattoo, 12));
        creator.set_frame(BodyFrame::Masculine);
        let recipe = *creator.recipe();
        assert_eq!(recipe.height_mm(), 2000);
        assert_eq!((recipe.face[3], recipe.body[12]), (0, SLIDER_MAX));
        assert_eq!(
            (recipe.hair_style, recipe.beard_style, recipe.tattoo),
            (23, 4, 12)
        );
        assert_eq!(recipe.preset, 2);
        let hex = recipe.to_hex();
        assert_eq!(hex.len(), 96);
        assert!(
            hex.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_eq!(CharacterAppearance::from_hex(&hex, &limits), Ok(recipe));

        // Compare keeps the edited look while the draft moves on; editing shows the draft.
        creator.toggle_compare();
        creator.randomize();
        assert_eq!(creator.recipe().validate(&limits), Ok(()));
        assert_eq!(creator.recipe().preset, 2);
        creator.toggle_compare();
        assert_eq!(creator.shown(), recipe);
        creator.step(Slider::Wrinkles, 1);
        assert_eq!(creator.comparing(), Some(false));
        creator.restore();
        assert_eq!(*creator.recipe(), catalog().preset(2));
        assert!(creator.choose_preset(4) && creator.recipe().preset == 4);
        assert!(!creator.choose_preset(6));
    }
}
