//! Mount Stable admission, private customization choices and an isolated 3D preview.

mod choices;
mod interaction;
mod layout;
mod ledger;
mod preview;
mod requests;

pub(super) use interaction::{update, world_controls_enabled};
pub(super) use layout::setup;
pub(super) use preview::{layer_preview, present};

use bevy::prelude::*;
use tbg_world_protocol::MountStyle;

use super::i18n;

#[derive(Component, Default)]
struct OptionIcon(Option<Choice>);

const CARD_BG: Color = super::hud::theme::CARD_BG;
const BORDER_BRASS: Color = super::hud::theme::PANEL_BORDER;
const BORDER_ACTIVE: Color = super::hud::theme::TEXT_GOLD;
const TEXT_IVORY: Color = super::hud::theme::TEXT_IVORY;
const TEXT_MUTED: Color = super::hud::theme::TEXT_MUTED;
const TEXT_GOLD: Color = super::hud::theme::TEXT_GOLD;
const OPTIONS_PER_PAGE: usize = 4;

#[derive(Resource, Default)]
pub(super) struct StableUiState {
    pub in_zone: bool,
    pub open: bool,
    /// Existing tours and the shared keyboard selector explicitly switch mounts.
    pub requested_mount: Option<&'static str>,
    inspected: Option<&'static str>,
    tab: Tab,
    page: usize,
    selection: Option<Choice>,
    compare: bool,
    view: Option<tbg_world_protocol::MountCustomizationView>,
    requests: requests::Requests,
}

impl StableUiState {
    fn inspect(&mut self, key: &'static str) {
        self.inspected = Some(key);
        self.page = 0;
        self.selection = None;
        self.compare = false;
        self.view = None;
    }

    fn preview_style(&self) -> MountStyle {
        let mut style = self
            .view
            .as_ref()
            .map_or_else(MountStyle::default, |view| view.style);
        if !self.compare {
            match self.selection {
                Some(Choice::Skin(id)) => style.skin = id,
                Some(Choice::Saddle(id)) => style.saddle = id,
                Some(Choice::SaddleSkin(id)) => style.saddle_skin = id,
                None => {}
            }
        }
        style
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Tab {
    #[default]
    Mount,
    Skins,
    Saddles,
    Armor,
    Accessories,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Mount,
        Self::Skins,
        Self::Saddles,
        Self::Armor,
        Self::Accessories,
    ];

    fn label(self, locale: i18n::Locale) -> &'static str {
        let (pt, en) = match self {
            Self::Mount => ("Montaria", "Mount"),
            Self::Skins => ("Skins", "Skins"),
            Self::Saddles => ("Selas", "Saddles"),
            Self::Armor => ("Armaduras", "Armor"),
            Self::Accessories => ("Acessórios", "Accessories"),
        };
        localize(locale, pt, en)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Skin(u16),
    Saddle(u16),
    SaddleSkin(u16),
}

#[derive(Clone, Copy, Component, Debug, PartialEq, Eq)]
enum Control {
    Inspect(&'static str),
    Tab(Tab),
    Row(usize),
    Previous,
    Next,
    Apply,
    Restore,
    Compare,
    UseMount,
    Retry,
}

#[derive(Component)]
struct StablePromptButton;

#[derive(Component)]
struct StableModal;

#[derive(Component)]
struct StableCloseButton;

#[derive(Component)]
enum StableLabel {
    Fixed(i18n::TextKey),
    Control(Control),
    MountName(&'static str),
    Heading,
    Experience,
    Detail,
    Outcome,
    PreviewHint,
}

fn localize<'a>(locale: i18n::Locale, pt: &'a str, en: &'a str) -> &'a str {
    match locale {
        i18n::Locale::PtBr => pt,
        i18n::Locale::EnUs => en,
    }
}

fn mount_ref(catalog: &super::GameCatalog, key: &str) -> Option<u16> {
    use tbg_world_core::content::{ContentId, DefinitionKind};
    catalog.0.content_ref(ContentId {
        kind: DefinitionKind::Mount,
        key,
    })
}
