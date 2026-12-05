//! Bilingual merchant captions and the player's feedback for every authoritative outcome.
use super::Mode;
use crate::game::{hunter_bag::tr, i18n::Locale};
use tbg_world_protocol::{MarketOffer, MarketResult, MarketView, ResultCode};

/// A feedback line and whether it reports success.
pub(super) fn outcome(
    l: Locale,
    view: Option<&MarketView>,
    refused: Option<ResultCode>,
    unanswered: bool,
) -> Option<(String, bool)> {
    if unanswered {
        return Some((
            tr(
                l,
                "Sem resposta do servidor. Repetir não cobra nem entrega duas vezes.",
                "No reply from the server. Retrying never charges or delivers twice.",
            )
            .into(),
            false,
        ));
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
        MarketResult::Ready => None,
        MarketResult::Applied => {
            let receipt = view.receipt.as_ref()?;
            let coins = receipt.coins.unsigned_abs();
            let text = match receipt.kind {
                1 => format!(
                    "{} {coins} TC",
                    tr(l, "Compra concluída: pagou", "Purchase complete: paid")
                ),
                2 => format!(
                    "{} {coins} TC",
                    tr(l, "Venda concluída: recebeu", "Sale complete: received")
                ),
                4 if coins > 0 => format!(
                    "{} {coins} TC",
                    tr(
                        l,
                        "Encomenda entregue: recebeu",
                        "Order delivered: received"
                    )
                ),
                4 => tr(l, "Encomenda entregue.", "Order delivered.").to_owned(),
                _ => tr(l, "Escambo concluído.", "Barter complete.").to_owned(),
            };
            Some((format!("{text}  ·  #{}", receipt.revision), true))
        }
        MarketResult::InsufficientFunds => failure("Saldo insuficiente.", "Not enough Tupi Coins."),
        MarketResult::InsufficientStock => failure(
            "Estoque insuficiente. A cotação foi atualizada.",
            "Not enough stock. The quote was refreshed.",
        ),
        MarketResult::InventoryFull => failure("Inventário cheio.", "Your bag is full."),
        MarketResult::MerchantNoFunds => failure(
            "O comerciante está sem fundos para comprar.",
            "The merchant has no funds to buy.",
        ),
        MarketResult::MerchantStockFull => failure(
            "O comerciante não precisa de mais deste material.",
            "The merchant needs no more of this material.",
        ),
        MarketResult::MissingItems => failure(
            "Esses materiais não estão livres na sua bolsa.",
            "Those materials are not free in your bag.",
        ),
        MarketResult::OfferChanged => failure(
            "Oferta alterada. Confira o novo preço antes de confirmar.",
            "The offer changed. Check the new price before confirming.",
        ),
        MarketResult::Stale => failure(
            "Operação desatualizada. Os dados foram atualizados.",
            "Outdated operation. The view was refreshed.",
        ),
        MarketResult::Conflict => failure(
            "Esta operação já foi registrada com outros termos.",
            "This operation was already recorded with other terms.",
        ),
        MarketResult::Unavailable => failure("Serviço indisponível.", "Service unavailable."),
        MarketResult::OrderFilled => failure(
            "Esta encomenda já foi atendida neste ciclo.",
            "This order is already filled for this cycle.",
        ),
        MarketResult::OrderLimit => failure(
            "Você já entregou o máximo desta encomenda neste ciclo.",
            "You already delivered your share of this order this cycle.",
        ),
    }
}

pub(super) fn confirm(l: Locale, mode: Mode) -> &'static str {
    match mode {
        Mode::Buy => tr(l, "Comprar", "Buy"),
        Mode::Sell => tr(l, "Vender", "Sell"),
        Mode::Barter => tr(l, "Trocar", "Trade"),
        Mode::Orders => tr(l, "Entregar", "Deliver"),
    }
}

pub(super) fn kind(l: Locale, kind: u8) -> &'static str {
    match kind {
        1 => tr(l, "Compra", "Purchase"),
        2 => tr(l, "Venda", "Sale"),
        4 => tr(l, "Encomenda", "Order"),
        _ => tr(l, "Escambo", "Barter"),
    }
}

/// A stock's hourly change, e.g. `+60/h`; `None` for a plain stock.
pub(super) fn rate(per_hour: i16) -> Option<String> {
    match per_hour {
        0 => None,
        n if n > 0 => Some(format!("+{n}/h")),
        n => Some(format!("−{}/h", n.unsigned_abs())),
    }
}

/// What the establishment's production does to this stock, for the selected offer.
pub(super) fn production(l: Locale, o: &MarketOffer) -> Option<String> {
    let n = o.per_hour.unsigned_abs();
    match o.per_hour {
        0 => None,
        p if p > 0 => Some(format!(
            "{} +{n} {} {}.",
            tr(l, "Produção:", "Production:"),
            tr(l, "por hora até", "per hour up to"),
            o.capacity
        )),
        _ => Some(format!(
            "{} {n} {}",
            tr(l, "Consumo da oficina:", "Workshop use:"),
            tr(l, "por hora.", "per hour.")
        )),
    }
}

/// Time left until a deadline, e.g. `3h 20m`.
pub(super) fn countdown(seconds: u32) -> String {
    let (h, m) = (seconds / 3_600, (seconds % 3_600) / 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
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

/// `dd/mm hh:mm` in UTC, without a calendar dependency.
pub(in crate::game) fn when(unix: u64) -> String {
    let days = unix / 86_400;
    let (h, m) = ((unix % 86_400) / 3_600, (unix % 3_600) / 60);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d:02}/{month:02} {h:02}:{m:02}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn eco07_rates_and_deadlines_read_compactly() {
        assert_eq!(super::rate(60).as_deref(), Some("+60/h"));
        assert_eq!(super::rate(-8).as_deref(), Some("−8/h"));
        assert_eq!(super::rate(0), None);
        assert_eq!(super::countdown(12_000), "3h 20m");
        assert_eq!(super::countdown(59), "0m");
    }

    #[test]
    fn receipt_dates_are_utc_day_month_and_time() {
        assert_eq!(super::when(0), "01/01 00:00");
        // 2026-12-03 15:04:05 UTC.
        assert_eq!(super::when(1_796_310_245), "03/12 15:04");
    }
}
