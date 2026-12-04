//! ECO05 wording shared by the stable's gear panel and the mount artisan: slot names, a
//! piece's modifiers, provenance, where it is, coat names and the authority's gear results.
use crate::game::{
    GameCatalog,
    hunter_bag::tr,
    i18n::{self, Locale},
    mount_profile::STABLE_MOUNTS,
};
use tbg_world_core::genetics::EffectiveStats;
use tbg_world_protocol::{GearMods, GearResult, ResultCode};

pub(in crate::game) fn slot(l: Locale, slot: u8) -> &'static str {
    match slot {
        0 => tr(l, "Sela", "Saddle"),
        1 => tr(l, "Cabeça", "Head"),
        2 => tr(l, "Corpo", "Body"),
        3 => tr(l, "Patas", "Legs"),
        _ => tr(l, "Acessório", "Accessory"),
    }
}

/// "+15 Vida · +12 Defesa · −3% Velocidade"; an empty list reads as structural only.
pub(in crate::game) fn mods(l: Locale, m: GearMods) -> String {
    let mut parts = Vec::new();
    let signed = |v: i16| {
        if v > 0 {
            format!("+{v}")
        } else {
            format!("−{}", v.unsigned_abs())
        }
    };
    for (value, name) in [
        (m.hp, tr(l, "Vida", "HP")),
        (m.damage, tr(l, "Dano", "Damage")),
        (m.defense, tr(l, "Defesa", "Defense")),
    ] {
        if value != 0 {
            parts.push(format!("{} {name}", signed(value)));
        }
    }
    if m.speed_bps != 0 {
        let percent = f32::from(m.speed_bps) / 100.;
        let text = format!("{percent:+.0}%").replace('-', "−");
        parts.push(format!("{text} {}", tr(l, "Velocidade", "Speed")));
    }
    if parts.is_empty() {
        tr(l, "Sem bônus", "No bonus").to_owned()
    } else {
        parts.join("  ·  ")
    }
}

pub(in crate::game) fn origin(l: Locale, origin: u8, maker: &str) -> String {
    match origin {
        1 => tr(
            l,
            "Sela histórica do dinossauro",
            "The dinosaur's historical saddle",
        )
        .into(),
        2 => tr(l, "Sela inicial", "Starter saddle").into(),
        3 => format!("{} {maker}", tr(l, "Feita por", "Made by")),
        4 => tr(l, "Encontrada em uma caçada", "Found on a hunt").into(),
        5 => tr(l, "Recompensa", "Reward").into(),
        _ => tr(l, "Procedência desconhecida", "Unknown provenance").into(),
    }
}

/// A coat's name from its public ordinal ("Raptor da Floresta").
pub(in crate::game) fn coat(l: Locale, game: &GameCatalog, ordinal: u16) -> String {
    let Some(id) = game.0.definition_id(ordinal) else {
        return tr(l, "Dinossauro", "Dinosaur").to_owned();
    };
    if id.key == "starter-mount" {
        return tr(l, "Raptor da Floresta", "Forest Raptor").to_owned();
    }
    i18n::display_name(l, id.key)
}

/// The coat's stable portrait, if the stable shows one.
pub(in crate::game) fn portrait(game: &GameCatalog, ordinal: u16) -> Option<&'static str> {
    let key = game.0.definition_id(ordinal)?.key;
    STABLE_MOUNTS
        .iter()
        .find(|m| m.catalog_key == key)
        .map(|m| m.icon_path)
}

/// Ground speed from the authority's step: 20 steps a second.
pub(in crate::game) fn speed(l: Locale, step_cm: i32) -> String {
    let text = format!("{:.1} m/s", step_cm as f32 / 5.0);
    if l == Locale::PtBr {
        text.replace('.', ",")
    } else {
        text
    }
}

/// The four stats the stable compares, with their labels.
pub(in crate::game) fn rows(l: Locale, s: EffectiveStats) -> [(&'static str, String); 4] {
    [
        (tr(l, "Vida", "HP"), s.max_hp.to_string()),
        (tr(l, "Dano", "Damage"), s.damage.to_string()),
        (tr(l, "Defesa", "Defense"), s.defense.to_string()),
        (tr(l, "Velocidade", "Speed"), speed(l, s.step_cm)),
    ]
}

/// The authority's answer to a gear request, or a refusal without a view.
pub(in crate::game) fn outcome(
    l: Locale,
    result: Option<GearResult>,
    refused: Option<ResultCode>,
) -> Option<(&'static str, bool)> {
    if let Some(code) = refused {
        return Some(match code {
            ResultCode::Busy => (
                tr(
                    l,
                    "A estrebaria está ocupada; tente de novo.",
                    "The stable is busy; try again.",
                ),
                false,
            ),
            _ => (
                tr(
                    l,
                    "Aqui não: troque equipamentos no balcão da Casa da Montaria, fora de combate e sem estar montando ou desmontando.",
                    "Not here: change gear at Casa da Montaria's counter, out of combat and not climbing on or off.",
                ),
                false,
            ),
        });
    }
    Some(match result? {
        GearResult::Ready => return None,
        GearResult::Applied => (tr(l, "Equipamento ajustado.", "Gear fitted."), true),
        GearResult::Stale | GearResult::Conflict => (
            tr(
                l,
                "A estrebaria mudou; a lista foi atualizada.",
                "The stable changed; the list was refreshed.",
            ),
            false,
        ),
        GearResult::NotOwned => (
            tr(
                l,
                "Essa peça ou esse dinossauro não é seu, ou a peça não está na bolsa.",
                "That piece or dinosaur is not yours, or the piece is not in your bag.",
            ),
            false,
        ),
        GearResult::Incompatible => (
            tr(
                l,
                "Essa peça não serve na anatomia deste dinossauro.",
                "That piece does not fit this dinosaur's anatomy.",
            ),
            false,
        ),
        GearResult::InventoryFull => (
            tr(
                l,
                "Sem espaço na bolsa para a peça retirada.",
                "No bag space for the piece coming off.",
            ),
            false,
        ),
        GearResult::Riding => (
            tr(
                l,
                "Desmonte para trocar os equipamentos do dinossauro que você monta.",
                "Dismount to change the gear of the dinosaur you ride.",
            ),
            false,
        ),
        GearResult::Unavailable => (
            tr(l, "Indisponível agora.", "Unavailable right now."),
            false,
        ),
    })
}
