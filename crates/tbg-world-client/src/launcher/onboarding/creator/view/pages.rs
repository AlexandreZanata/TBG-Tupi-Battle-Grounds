//! The five editing tabs: body, face, hair, skin and identity.

use bevy::prelude::*;
use tbg_world_core::{
    BodyFrame,
    appearance::{BODY_SLIDERS, FACE_SLIDERS},
};

use super::{
    super::{
        action::Action,
        edit::{Feature, Slider},
        names,
        state::Creator,
    },
    widgets,
};
use crate::{
    appearance::catalog::{catalog, localized},
    game::i18n::{Locale, UiFont},
    launcher::{
        Choice,
        account::wording as w,
        components::{MUTED, button, label, row},
    },
};

/// What every tab drawer receives.
pub(super) struct Ctx<'a> {
    pub(super) creator: &'a Creator,
    pub(super) l: Locale,
    pub(super) f: &'a UiFont,
}

pub(super) fn body(c: &mut Commands, p: Entity, x: &Ctx) {
    let frame = x.creator.recipe().frame;
    widgets::heading(
        c,
        p,
        w(x.l, "Body frame", "Estrutura corporal"),
        names::frame(frame, x.l),
        x.f,
    );
    let chips = widgets::wrap(c, p);
    for option in [BodyFrame::Masculine, BodyFrame::Feminine] {
        widgets::chip(
            c,
            chips,
            Choice::Creator(Action::Frame(option)),
            names::frame(option, x.l),
            None,
            option == frame,
            x.f,
        );
    }
    widgets::heading(c, p, w(x.l, "Proportions", "Proporções"), "", x.f);
    sliders(c, p, x, (0..BODY_SLIDERS).map(index).map(Slider::Body));
}

pub(super) fn face(c: &mut Commands, p: Entity, x: &Ctx) {
    options(c, p, x, Feature::FaceShape);
    options(c, p, x, Feature::EyeColor);
    widgets::heading(
        c,
        p,
        w(x.l, "Features", "Traços"),
        w(
            x.l,
            "adjusted from the face shape",
            "ajustes sobre o formato",
        ),
        x.f,
    );
    sliders(c, p, x, (0..FACE_SLIDERS).map(index).map(Slider::Face));
}

pub(super) fn hair(c: &mut Commands, p: Entity, x: &Ctx) {
    for feature in [
        Feature::HairStyle,
        Feature::HairColor,
        Feature::Beard,
        Feature::Brow,
    ] {
        options(c, p, x, feature);
    }
}

pub(super) fn skin(c: &mut Commands, p: Entity, x: &Ctx) {
    options(c, p, x, Feature::SkinTone);
    widgets::heading(c, p, w(x.l, "Marks of time", "Marcas do tempo"), "", x.f);
    sliders(c, p, x, [Slider::Freckles, Slider::Wrinkles].into_iter());
    options(c, p, x, Feature::Scar);
}

pub(super) fn identity(c: &mut Commands, p: Entity, x: &Ctx) {
    let current = x.creator.preset();
    widgets::heading(
        c,
        p,
        w(x.l, "Starting look", "Ponto de partida"),
        names::preset_name(x.creator, x.l),
        x.f,
    );
    let chips = widgets::wrap(c, p);
    for (preset, entry) in (0..=u8::MAX).zip(&catalog().presets) {
        widgets::chip(
            c,
            chips,
            Choice::Creator(Action::Preset(preset)),
            localized(&entry.name, x.l),
            None,
            preset == current,
            x.f,
        );
    }
    options(c, p, x, Feature::Paint);
    options(c, p, x, Feature::Tattoo);
    let actions = row(c, p);
    for (action, caption) in [
        (Action::Randomize, w(x.l, "Randomize", "Aleatório")),
        (Action::Restore, w(x.l, "Restore", "Restaurar")),
    ] {
        button(c, actions, Choice::Creator(action), caption, false, x.f);
    }
    label(
        c,
        p,
        w(
            x.l,
            "Restore returns every choice to the starting look.",
            "Restaurar devolve todas as escolhas ao ponto de partida.",
        ),
        13.,
        MUTED,
        x.f,
    );
}

/// A feature's heading and its catalog entries as chips or colour swatches.
fn options(c: &mut Commands, p: Entity, x: &Ctx, feature: Feature) {
    let chosen = x.creator.feature(feature);
    widgets::heading(
        c,
        p,
        names::feature(feature, x.l),
        names::chosen(feature, x.creator.recipe(), x.l),
        x.f,
    );
    let entries = widgets::wrap(c, p);
    for (value, (entry, color)) in (0..=u8::MAX).zip(feature.options()) {
        let action = Choice::Creator(Action::Pick(feature, value));
        match color.filter(|_| feature.swatches()) {
            Some(color) => widgets::swatch(c, entries, action, color, value == chosen),
            None => widgets::chip(
                c,
                entries,
                action,
                localized(entry, x.l),
                color,
                value == chosen,
                x.f,
            ),
        }
    }
}

fn sliders(c: &mut Commands, p: Entity, x: &Ctx, list: impl Iterator<Item = Slider>) {
    for slider in list {
        let readout = names::readout(x.creator.recipe(), slider, x.l);
        let line = (
            names::slider(slider, x.l),
            x.creator.slider(slider),
            readout.as_str(),
        );
        widgets::slider(c, p, slider, line, x.f);
    }
}

/// Slider counts are compile-time constants far below 256.
fn index(position: usize) -> u8 {
    u8::try_from(position).unwrap_or(u8::MAX)
}
