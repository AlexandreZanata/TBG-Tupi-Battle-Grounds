//! ADR-0048 wording of the equipment screen: slot, weight-class and set names, a piece's
//! bonuses and provenance, and the authority's outfit results.
use crate::game::{hunter_bag::tr, i18n::Locale};
use tbg_world_protocol::{OutfitResult, ResultCode, WearMods};

pub(in crate::game) fn slot(l: Locale, slot: u8) -> &'static str {
    match slot {
        0 => tr(l, "Cabeça", "Head"),
        1 => tr(l, "Peito", "Chest"),
        2 => tr(l, "Ombros", "Shoulders"),
        3 => tr(l, "Braços", "Arms"),
        4 => tr(l, "Mãos", "Hands"),
        5 => tr(l, "Pernas", "Legs"),
        6 => tr(l, "Pés", "Feet"),
        7 => tr(l, "Cintura", "Waist"),
        8 => tr(l, "Costas", "Back"),
        9 => tr(l, "Mochila", "Backpack"),
        10 => tr(l, "Amuleto", "Amulet"),
        11 => tr(l, "Anel esquerdo", "Left ring"),
        12 => tr(l, "Anel direito", "Right ring"),
        _ => tr(l, "Utilitário", "Utility"),
    }
}

pub(in crate::game) fn class(l: Locale, class: &str) -> &'static str {
    match class {
        "light" => tr(l, "Leve", "Light"),
        "medium" => tr(l, "Média", "Medium"),
        _ => tr(l, "Pesada", "Heavy"),
    }
}

pub(in crate::game) fn set(l: Locale, set: &str) -> &'static str {
    match set {
        "explorer" => tr(l, "Explorador", "Explorer"),
        "hunter" => tr(l, "Caçador", "Hunter"),
        "ancestral_bone" => tr(l, "Armadura de Osso Ancestral", "Ancestral Bone Armor"),
        "colossus" => tr(l, "Armadura Colosso", "Colossus Armor"),
        "war" => tr(l, "Armadura de Guerra", "War Armor"),
        "herbalist" => tr(l, "Traje do Herbalista", "Herbalist Garb"),
        "guardian" => tr(l, "Traje do Guardião Ancestral", "Ancestral Guardian Garb"),
        _ => tr(l, "Conjunto", "Set"),
    }
}

pub(super) fn rarity(l: Locale, rarity: u8) -> &'static str {
    match rarity {
        0 => tr(l, "Comum", "Common"),
        1 => tr(l, "Incomum", "Uncommon"),
        2 => tr(l, "Rara", "Rare"),
        _ => tr(l, "Lendária", "Legendary"),
    }
}

fn signed(value: i32) -> String {
    if value >= 0 {
        format!("+{value}")
    } else {
        format!("−{}", value.unsigned_abs())
    }
}

/// "+6 Vida · +6 Defesa · −0,8% Mobilidade · +6 espaços"; nothing reads as cosmetic only.
pub(in crate::game) fn mods(l: Locale, m: WearMods) -> String {
    let mut parts = Vec::new();
    for (value, name) in [
        (m.hp, tr(l, "Vida", "HP")),
        (m.defense, tr(l, "Defesa", "Defense")),
    ] {
        if value != 0 {
            parts.push(format!("{} {name}", signed(i32::from(value))));
        }
    }
    if m.speed_bps != 0 {
        parts.push(format!(
            "{} {}",
            percent(l, m.speed_bps),
            tr(l, "Mobilidade", "Mobility")
        ));
    }
    if m.bag > 0 {
        parts.push(format!(
            "+{} {}",
            m.bag,
            tr(l, "espaços na bolsa", "bag slots")
        ));
    }
    if parts.is_empty() {
        tr(
            l,
            "Sem atributos: só aparência",
            "No attributes: looks only",
        )
        .to_owned()
    } else {
        parts.join("  ·  ")
    }
}

/// Basis points as a signed percentage with one decimal ("−0,8%").
pub(super) fn percent(l: Locale, bps: i16) -> String {
    let text = format!("{:+.1}%", f32::from(bps) / 100.).replace('-', "−");
    if l == Locale::PtBr {
        text.replace('.', ",")
    } else {
        text
    }
}

pub(in crate::game) fn origin(l: Locale, origin: u8, maker: &str) -> String {
    match origin {
        2 => tr(l, "Peça inicial", "Starter piece").into(),
        3 => format!("{} {maker}", tr(l, "Feita por", "Made by")),
        4 => tr(l, "Encontrada em uma caçada", "Found on a hunt").into(),
        5 => tr(l, "Recompensa", "Reward").into(),
        _ => tr(l, "Procedência desconhecida", "Unknown provenance").into(),
    }
}

/// The authority's answer to an outfit request, or a refusal without a view.
pub(super) fn outcome(
    l: Locale,
    result: Option<OutfitResult>,
    refused: Option<ResultCode>,
) -> Option<(&'static str, bool)> {
    if let Some(code) = refused {
        return Some(match code {
            ResultCode::Busy => (tr(l, "Ocupado; tente de novo.", "Busy; try again."), false),
            _ => (
                tr(
                    l,
                    "Agora não: troque peças a pé, vivo e fora de combate, sem montar ou desmontar.",
                    "Not now: change pieces on foot, alive and out of combat, not climbing on or off.",
                ),
                false,
            ),
        });
    }
    Some(match result? {
        OutfitResult::Ready => return None,
        OutfitResult::Applied => (tr(l, "Equipamento ajustado.", "Outfit updated."), true),
        OutfitResult::Stale | OutfitResult::Conflict => (
            tr(
                l,
                "O equipamento mudou; a lista foi atualizada.",
                "The outfit changed; the list was refreshed.",
            ),
            false,
        ),
        OutfitResult::NotOwned => (
            tr(
                l,
                "Essa peça não está na sua bolsa, ou não há nada vestido ali.",
                "That piece is not in your bag, or nothing is worn there.",
            ),
            false,
        ),
        OutfitResult::Incompatible => (
            tr(
                l,
                "Essa peça não serve nesse lugar.",
                "That piece does not fit there.",
            ),
            false,
        ),
        OutfitResult::InventoryFull => (
            tr(
                l,
                "Sem espaço na bolsa para a peça que sai.",
                "No bag space for the piece coming off.",
            ),
            false,
        ),
        OutfitResult::BagInUse => (
            tr(
                l,
                "Esvazie os espaços extras da mochila antes de tirá-la.",
                "Empty the backpack's extra slots before taking it off.",
            ),
            false,
        ),
        OutfitResult::Reserved => (
            tr(
                l,
                "Essa peça está reservada em uma troca.",
                "That piece is reserved for a trade.",
            ),
            false,
        ),
        OutfitResult::NotDyeable => (
            tr(
                l,
                "Essa peça não aceita tingimento.",
                "That piece takes no dye.",
            ),
            false,
        ),
        OutfitResult::Unavailable => (
            tr(
                l,
                "Agora não: troque peças a pé, vivo e fora de combate.",
                "Not now: change pieces on foot, alive and out of combat.",
            ),
            false,
        ),
    })
}

/// Why the explorer cannot change pieces now; `None` when it can.
pub(super) fn access(l: Locale, access: super::access::Access) -> Option<&'static str> {
    use super::access::Access;
    Some(match access {
        Access::Free => return None,
        Access::Mounted => tr(
            l,
            "Desmonte para trocar peças.",
            "Dismount to change pieces.",
        ),
        Access::Fighting => tr(
            l,
            "Saia do combate para trocar peças.",
            "Leave combat to change pieces.",
        ),
        Access::Down => tr(
            l,
            "Recupere-se para trocar peças.",
            "Recover to change pieces.",
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0048_bonuses_read_as_the_authority_sends_them() {
        let heavy = WearMods {
            hp: 6,
            defense: 12,
            speed_bps: -150,
            bag: 0,
        };
        assert_eq!(
            mods(Locale::PtBr, heavy),
            "+6 Vida  ·  +12 Defesa  ·  −1,5% Mobilidade"
        );
        let pack = WearMods {
            bag: 6,
            ..WearMods::default()
        };
        assert_eq!(mods(Locale::EnUs, pack), "+6 bag slots");
        assert_eq!(
            mods(Locale::EnUs, WearMods::default()),
            "No attributes: looks only"
        );
    }
}
