//! Bilingual settings copy, including descriptions of the graphics profiles and Automatic.

use super::{panel::Section, quality::Detail};
use crate::game::i18n::{Locale, TextKey, UiFont, tr, ui_text_font};
use bevy::prelude::*;

#[derive(Clone, Copy)]
pub(super) enum Label {
    Text(TextKey),
    Section(Section),
    Heading(Section),
    GraphicsSummary,
    Profile(Detail),
    ProfileSummary(Detail),
    ProfileAuto,
    ProfileAutoSummary,
    Passage,
    Camera,
}

impl Label {
    fn text(self, locale: Locale) -> &'static str {
        let (en, pt) = match self {
            Self::Text(key) => return tr(locale, key),
            Self::Section(Section::General) => ("General", "Geral"),
            Self::Section(Section::Audio) => ("Audio", "Áudio"),
            Self::Section(Section::Graphics) => ("Graphics", "Gráficos"),
            Self::Section(Section::Controls) => ("Controls", "Controles"),
            Self::Heading(Section::General) => return tr(locale, TextKey::SettingsLanguage),
            Self::Heading(Section::Audio) => ("Sound and voices", "Sons e vozes"),
            Self::Heading(Section::Graphics) => ("Graphics quality", "Qualidade gráfica"),
            Self::Heading(Section::Controls) => ("Camera controls", "Controles da câmera"),
            Self::GraphicsSummary => (
                "Adjust vegetation, wind, clouds, and ambient wildlife.",
                "Ajuste a vegetação, o vento, as nuvens e a fauna ambiente.",
            ),
            Self::ProfileAuto => ("Automatic", "Automático"),
            Self::ProfileAutoSummary => (
                "Picks the profile your computer runs best.",
                "Escolhe o perfil ideal para o seu computador.",
            ),
            Self::Profile(Detail::Low) => ("Low", "Baixo"),
            Self::Profile(Detail::Medium) => ("Medium", "Médio"),
            Self::Profile(Detail::High) => ("High", "Alto"),
            Self::Profile(Detail::Ultra) => ("Ultra", "Extra-alto"),
            Self::ProfileSummary(Detail::Low) => (
                "Lighter vegetation and atmospheric effects.",
                "Vegetação e efeitos atmosféricos mais leves.",
            ),
            Self::ProfileSummary(Detail::Medium) => (
                "A balance of scenery detail and performance.",
                "Equilíbrio entre detalhes do cenário e desempenho.",
            ),
            Self::ProfileSummary(Detail::High) => (
                "Richer scenery across the frontier.",
                "Cenário mais rico em toda a fronteira.",
            ),
            Self::ProfileSummary(Detail::Ultra) => (
                "The longest range for scenery details.",
                "Maior alcance dos detalhes do cenário.",
            ),
            Self::Passage => ("Passage energy", "Energia das passagens"),
            Self::Camera => ("Perspective", "Perspectiva"),
        };
        match locale {
            Locale::PtBr => pt,
            Locale::EnUs => en,
        }
    }
}

#[derive(Component)]
pub(super) struct Translated(Label);

impl Translated {
    pub(super) fn apply(&self, locale: Locale, text: &mut Mut<Text>) {
        let copy = self.0.text(locale);
        if text.0 != copy {
            text.0 = copy.to_owned();
        }
    }
}

pub(super) fn text(
    parent: &mut ChildSpawnerCommands,
    locale: Locale,
    label: Label,
    font: TextFont,
    color: Color,
) -> Entity {
    parent
        .spawn((
            Translated(label),
            Text::new(label.text(locale)),
            font,
            TextColor(color),
        ))
        .id()
}

pub(super) fn ui_label(
    parent: &mut ChildSpawnerCommands,
    locale: Locale,
    label: Label,
    font: &UiFont,
    size: f32,
    color: Color,
) -> Entity {
    text(parent, locale, label, ui_text_font(font, size), color)
}
