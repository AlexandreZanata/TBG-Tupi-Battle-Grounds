//! Portuguese and English wording of the creator: tabs, sliders, features, views and readouts.

use tbg_world_core::{
    BodyFrame, CharacterAppearance,
    appearance::{BODY_SLIDERS, FACE_SLIDERS, SLIDER_NEUTRAL},
};

use super::{
    edit::{Feature, Slider},
    stage::View,
    state::{Creator, CreatorMode, Tab},
};
use crate::{
    appearance::catalog::{catalog, localized},
    game::i18n::Locale,
    launcher::account::wording as w,
};

pub(super) fn tab(tab: Tab, l: Locale) -> &'static str {
    match tab {
        Tab::Body => w(l, "Body", "Corpo"),
        Tab::Face => w(l, "Face", "Rosto"),
        Tab::Hair => w(l, "Hair", "Cabelo"),
        Tab::Skin => w(l, "Skin", "Pele"),
        Tab::Identity => w(l, "Identity", "Identidade"),
        Tab::Confirm => w(l, "Confirm", "Confirmação"),
    }
}

/// The primary button: the next tab, or leaving the creator from its last one.
pub(super) fn primary(creator: &Creator, l: Locale) -> &'static str {
    match (creator.tab.next(), creator.mode) {
        (Some(Tab::Face), _) => w(l, "Next: Face ›", "Próximo: Rosto ›"),
        (Some(Tab::Hair), _) => w(l, "Next: Hair ›", "Próximo: Cabelo ›"),
        (Some(Tab::Skin), _) => w(l, "Next: Skin ›", "Próximo: Pele ›"),
        (Some(Tab::Identity), _) => w(l, "Next: Identity ›", "Próximo: Identidade ›"),
        (Some(_), _) => w(l, "Next: Confirm ›", "Próximo: Confirmação ›"),
        (None, CreatorMode::Onboarding) => w(l, "Continue", "Continuar"),
        (None, CreatorMode::LegacyOnce) => w(l, "Save my look", "Salvar minha aparência"),
    }
}

const BODY: [(&str, &str); BODY_SLIDERS] = [
    ("Height", "Altura"),
    ("Body mass", "Massa corporal"),
    ("Body fat", "Gordura"),
    ("Muscle", "Musculatura"),
    ("Shoulders", "Ombros"),
    ("Chest", "Peito"),
    ("Belly", "Barriga"),
    ("Waist", "Cintura"),
    ("Hips", "Quadril"),
    ("Arms", "Braços"),
    ("Legs", "Pernas"),
    ("Neck", "Pescoço"),
    ("Leg proportion", "Proporção das pernas"),
];

const FACE: [(&str, &str); FACE_SLIDERS] = [
    ("Face width", "Largura do rosto"),
    ("Face height", "Altura do rosto"),
    ("Jaw", "Mandíbula"),
    ("Chin", "Queixo"),
    ("Cheekbones", "Maçãs do rosto"),
    ("Nose length", "Comprimento do nariz"),
    ("Nose width", "Largura do nariz"),
    ("Nose projection", "Projeção do nariz"),
    ("Eye height", "Altura dos olhos"),
    ("Eye spacing", "Distância dos olhos"),
    ("Eye opening", "Abertura dos olhos"),
    ("Brow height", "Altura das sobrancelhas"),
    ("Lips", "Lábios"),
    ("Mouth width", "Largura da boca"),
    ("Ear size", "Tamanho das orelhas"),
    ("Ear shape", "Formato das orelhas"),
    ("Expression", "Expressão"),
    ("Apparent age", "Idade aparente"),
];

pub(super) fn slider(slider: Slider, l: Locale) -> &'static str {
    let pair = match slider {
        Slider::Body(index) => BODY.get(usize::from(index)),
        Slider::Face(index) => FACE.get(usize::from(index)),
        Slider::Wrinkles => Some(&("Wrinkles", "Rugas")),
        Slider::Freckles => Some(&("Freckles", "Sardas")),
    };
    pair.map_or("", |(english, portuguese)| w(l, english, portuguese))
}

/// The value shown beside a slider: metres for the height, a signed offset from the face
/// shape for face sliders, otherwise 0–100.
pub(in crate::launcher) fn readout(
    recipe: &CharacterAppearance,
    slider: Slider,
    l: Locale,
) -> String {
    let value = slider.get(recipe);
    match slider {
        Slider::Body(0) => height(recipe, l),
        Slider::Face(_) => match i16::from(value) - i16::from(SLIDER_NEUTRAL) {
            0 => "0".to_owned(),
            offset if offset > 0 => format!("+{offset}"),
            offset => format!("−{}", -offset),
        },
        _ => value.to_string(),
    }
}

/// Standing height in metres with the locale's separator; 5 mm steps keep a third decimal.
pub(in crate::launcher) fn height(recipe: &CharacterAppearance, l: Locale) -> String {
    let mm = recipe.height_mm();
    let separator = if l == Locale::PtBr { ',' } else { '.' };
    let (whole, rest) = (mm / 1000, mm % 1000);
    if rest % 10 == 0 {
        format!("{whole}{separator}{:02} m", rest / 10)
    } else {
        format!("{whole}{separator}{rest:03} m")
    }
}

pub(super) fn frame(frame: BodyFrame, l: Locale) -> &'static str {
    match frame {
        BodyFrame::Masculine => w(l, "Masculine", "Masculina"),
        BodyFrame::Feminine => w(l, "Feminine", "Feminina"),
    }
}

pub(super) fn feature(feature: Feature, l: Locale) -> &'static str {
    match feature {
        Feature::FaceShape => w(l, "Face shape", "Formato do rosto"),
        Feature::SkinTone => w(l, "Skin tone", "Tom de pele"),
        Feature::EyeColor => w(l, "Eye color", "Cor dos olhos"),
        Feature::HairStyle => w(l, "Hairstyle", "Penteado"),
        Feature::HairColor => w(l, "Hair color", "Cor do cabelo"),
        Feature::Beard => w(l, "Beard", "Barba"),
        Feature::Brow => w(l, "Brows", "Sobrancelhas"),
        Feature::Scar => w(l, "Scar", "Cicatriz"),
        Feature::Paint => w(l, "Face paint", "Pintura"),
        Feature::Tattoo => w(l, "Tattoo", "Tatuagem"),
    }
}

/// The catalog name of the entry a recipe selects for a feature.
pub(super) fn chosen(feature: Feature, recipe: &CharacterAppearance, l: Locale) -> &'static str {
    feature
        .options()
        .get(usize::from(feature.get(recipe)))
        .map_or("—", |(names, _)| localized(names, l))
}

pub(in crate::launcher) fn preset_name(creator: &Creator, l: Locale) -> &'static str {
    catalog()
        .presets
        .get(usize::from(creator.preset()))
        .map_or("", |preset| localized(&preset.name, l))
}

pub(super) fn view(view: View, l: Locale) -> &'static str {
    match view {
        View::Front => w(l, "Front", "Frente"),
        View::Side => w(l, "Side", "Lado"),
        View::Back => w(l, "Back", "Costas"),
        View::Face => w(l, "Face", "Rosto"),
        View::FullBody => w(l, "Full body", "Corpo inteiro"),
    }
}

/// The compare button names what pressing it will show next.
pub(super) fn compare(comparing: Option<bool>, l: Locale) -> &'static str {
    match comparing {
        None => w(l, "Compare", "Comparar"),
        Some(false) => w(l, "Compare: show before", "Comparar: ver antes"),
        Some(true) => w(l, "Compare: show current", "Comparar: ver atual"),
    }
}

/// Recipe parts named by the catalog's permanence lists, as they read inside a sentence.
const PARTS: [(&str, &str, &str); 15] = [
    ("frame", "body frame", "estrutura corporal"),
    ("body", "body proportions", "proporções do corpo"),
    ("face", "facial features", "traços do rosto"),
    ("face_shape", "face shape", "formato do rosto"),
    ("skin_tone", "skin tone", "tom de pele"),
    ("eye_color", "eye color", "cor dos olhos"),
    ("wrinkles", "wrinkles", "rugas"),
    ("freckles", "freckles", "sardas"),
    ("scar", "scar", "cicatriz"),
    ("tattoo", "tattoo", "tatuagem"),
    ("hair_style", "hairstyle", "penteado"),
    ("hair_color", "hair color", "cor do cabelo"),
    ("beard_style", "beard", "barba"),
    ("brow_style", "brows", "sobrancelhas"),
    ("paint", "face paint", "pintura"),
];

/// "a, b and c" from catalog part ids; an id this build does not know reads as itself.
pub(super) fn parts(ids: &[String], l: Locale) -> String {
    let items: Vec<String> = ids
        .iter()
        .map(|id| {
            PARTS.iter().find(|part| part.0 == id).map_or_else(
                || id.replace('_', " "),
                |part| w(l, part.1, part.2).to_owned(),
            )
        })
        .collect();
    match items.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {} {last}", rest.join(", "), w(l, "and", "e")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0047_creator_readouts_use_metres_offsets_and_sentence_lists() {
        let mut recipe = CharacterAppearance::default();
        assert_eq!(height(&recipe, Locale::PtBr), "1,75 m");
        recipe.body[0] = 51;
        assert_eq!(height(&recipe, Locale::EnUs), "1.755 m");
        recipe.face[2] = 38;
        assert_eq!(readout(&recipe, Slider::Face(2), Locale::EnUs), "−12");
        let ids = [
            "hair_style".to_owned(),
            "paint".to_owned(),
            "beard_style".to_owned(),
        ];
        assert_eq!(parts(&ids, Locale::PtBr), "penteado, pintura e barba");
    }
}
