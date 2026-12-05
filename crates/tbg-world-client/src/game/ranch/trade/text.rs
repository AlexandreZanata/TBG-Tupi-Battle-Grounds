//! Bilingual ranch counter captions and the buyer's feedback for every authoritative outcome.
use crate::game::{hunter_bag::tr, i18n::Locale, ranch::stock};
use tbg_world_protocol::{RanchPayment, RanchResult, RanchView, ResultCode};

pub(super) fn payment(l: Locale, p: RanchPayment) -> &'static str {
    match p {
        RanchPayment::Coins => tr(l, "Moedas", "Coins"),
        RanchPayment::Materials => tr(l, "Materiais", "Materials"),
        RanchPayment::Mixed => tr(l, "Misto", "Mixed"),
    }
}

fn receipt(l: Locale, view: &RanchView) -> Option<String> {
    let r = view.receipt.as_ref()?;
    let paid = match (r.coins, r.units) {
        (coins, 0) => format!("{coins} TC"),
        (0, units) => format!("{units} {}", tr(l, "lotes de ração", "feed bundles")),
        (coins, units) => format!(
            "{units} {} + {coins} TC",
            tr(l, "lotes de ração", "feed bundles")
        ),
    };
    Some(format!(
        "{} {} Nº {} ({paid}). {}",
        tr(l, "Compra concluída:", "Purchase complete:"),
        stock::coat_name(l, &r.coat),
        r.instance,
        tr(
            l,
            "O animal já é seu: escolha-o na Casa da Montaria.",
            "The animal is yours: choose it at Casa da Montaria.",
        ),
    ))
}

/// A feedback line and whether it reports success.
pub(super) fn outcome(
    l: Locale,
    view: Option<&RanchView>,
    refused: Option<ResultCode>,
    unanswered: bool,
) -> Option<(String, bool)> {
    if unanswered {
        let text = tr(
            l,
            "Sem resposta do servidor. Repetir não cobra nem entrega duas vezes.",
            "No reply from the server. Retrying never charges or hands over twice.",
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
                "Fora do alcance do balcão ou serviço indisponível.",
                "Out of the counter's reach or service unavailable.",
            )
        };
        return Some((text.into(), false));
    }
    let view = view?;
    let failure = |pt: &str, en: &str| Some((tr(l, pt, en).to_owned(), false));
    match view.result {
        RanchResult::Ready => None,
        RanchResult::Applied => receipt(l, view).map(|text| (text, true)),
        RanchResult::Stale => failure(
            "A sua visão estava desatualizada; o estoque foi atualizado.",
            "Your view was out of date; the stock has been refreshed.",
        ),
        RanchResult::OfferChanged => failure(
            "A oferta mudou. Confira o novo preço antes de comprar.",
            "The offer changed. Check the new price before buying.",
        ),
        RanchResult::Sold => failure(
            "Este animal acabou de ser vendido a outro explorador.",
            "This animal was just sold to another explorer.",
        ),
        RanchResult::InsufficientFunds => {
            failure("Tupi Coins insuficientes.", "Not enough Tupi Coins.")
        }
        RanchResult::MissingItems => failure(
            "Faltam materiais na bolsa para esta forma de pagamento.",
            "Your bag lacks the materials for this payment.",
        ),
        RanchResult::RosterFull => failure("O seu plantel está cheio.", "Your roster is full."),
        RanchResult::Conflict => failure(
            "Esta compra já foi registrada com outros termos.",
            "This purchase was already recorded with other terms.",
        ),
        RanchResult::Unavailable => failure(
            "Este animal não está disponível.",
            "This animal is not available.",
        ),
    }
}
