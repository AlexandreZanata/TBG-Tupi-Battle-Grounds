//! Bilingual workshop captions and the player's feedback for every authoritative outcome.
use crate::game::{
    hunter_bag::{item_title, tr},
    i18n::Locale,
};
use tbg_world_protocol::{CraftResult, CraftView, ResultCode};

/// A feedback line and whether it reports success.
pub(super) fn outcome(
    l: Locale,
    view: Option<&CraftView>,
    refused: Option<ResultCode>,
    unanswered: bool,
) -> Option<(String, bool)> {
    if unanswered {
        let text = tr(
            l,
            "Sem resposta do servidor. Repetir nunca consome os materiais duas vezes.",
            "No reply from the server. Retrying never consumes the materials twice.",
        );
        return Some((text.into(), false));
    }
    if let Some(code) = refused {
        let text = if code == ResultCode::Busy {
            tr(
                l,
                "Servidor ocupado, tente novamente.",
                "Server busy, try again.",
            )
        } else {
            tr(
                l,
                "Fora do alcance da ferraria ou serviço indisponível.",
                "Out of the forge's reach or service unavailable.",
            )
        };
        return Some((text.into(), false));
    }
    let view = view?;
    let failure = |pt: &str, en: &str| Some((tr(l, pt, en).to_owned(), false));
    match view.result {
        CraftResult::Ready => None,
        CraftResult::Applied => {
            let r = view.receipt.as_ref()?;
            let made = format!(
                "{} × {}",
                r.output.quantity,
                item_title(l, &r.output.item_id)
            );
            let head = tr(l, "Fabricado", "Crafted");
            Some((format!("{head}: {made}  ·  #{}", r.revision), true))
        }
        CraftResult::MissingItems => failure(
            "Faltam materiais livres na bolsa.",
            "Not enough free materials in your bag.",
        ),
        CraftResult::InventoryFull => failure(
            "O resultado não cabe na bolsa.",
            "The result does not fit in your bag.",
        ),
        CraftResult::InsufficientFunds => failure("Saldo insuficiente.", "Not enough Tupi Coins."),
        CraftResult::BatchTooLarge => failure(
            "Quantidade acima do limite da estação.",
            "Quantity above the station's limit.",
        ),
        CraftResult::RecipeChanged => failure(
            "As receitas mudaram. Confira antes de fabricar.",
            "The recipes changed. Check them before crafting.",
        ),
        CraftResult::Stale => failure(
            "Operação desatualizada. Os dados foram atualizados.",
            "Outdated operation. The view was refreshed.",
        ),
        CraftResult::Conflict => failure(
            "Esta operação já foi registrada com outros termos.",
            "This operation was already recorded with other terms.",
        ),
        CraftResult::Unavailable => failure(
            "Receita indisponível agora.",
            "Recipe unavailable right now.",
        ),
    }
}

pub(super) fn category(l: Locale, category: u8) -> &'static str {
    if category == 2 {
        tr(l, "Componente", "Component")
    } else {
        tr(l, "Refinamento", "Refinement")
    }
}

pub(super) fn rarity(l: Locale, level: u8) -> &'static str {
    match level {
        0 => tr(l, "Comum", "Common"),
        1 => tr(l, "Incomum", "Uncommon"),
        2 => tr(l, "Raro", "Rare"),
        _ => tr(l, "Lendário", "Legendary"),
    }
}

/// Why a listed recipe cannot be crafted, if it cannot.
pub(super) fn status(l: Locale, status: u8) -> Option<&'static str> {
    match status {
        0 => None,
        1 => Some(tr(
            l,
            "Aguarda uma fonte de minério no mundo",
            "Awaiting an ore source in the world",
        )),
        _ => Some(tr(l, "Desativada", "Disabled")),
    }
}

/// `dd/mm hh:mm` in UTC, without a calendar dependency (shared with the market panel).
pub(super) fn when(unix: u64) -> String {
    crate::game::market::when(unix)
}
