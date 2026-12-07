//! ECO06 wording shared by the vitals block, the counters and the notices: reputation and
//! notoriety names, timers, goods lists and what the authority answered.

use tbg_world_core::Reputation;
use tbg_world_protocol::{LifeResult, LootGood, ResultCode};

use crate::game::{
    hunter_bag::{item_title, tr},
    i18n::Locale,
};

pub(in crate::game) fn reputation(l: Locale, reputation: Reputation) -> &'static str {
    match reputation {
        Reputation::Citizen => tr(l, "Cidadão", "Citizen"),
        Reputation::Vigilante => tr(l, "Justiceiro", "Vigilante"),
        Reputation::Outsider => tr(l, "Forasteiro", "Outsider"),
        Reputation::Fugitive => tr(l, "Foragido", "Fugitive"),
        Reputation::Bandit => tr(l, "Bandido", "Bandit"),
    }
}

/// The notoriety of a bandit's current streak (ADR-0041 §7); none below one unlawful kill.
pub(in crate::game) fn notoriety(l: Locale, level: u8) -> Option<&'static str> {
    Some(match level {
        1 => tr(l, "Procurado", "Wanted"),
        2 => tr(l, "Perigoso", "Dangerous"),
        3 => tr(l, "Criminoso habitual", "Habitual criminal"),
        4.. => tr(l, "Fora da lei", "Outlaw"),
        0 => return None,
    })
}

/// "Bandido · Perigoso", "Forasteiro" or "Cidadão".
pub(in crate::game) fn standing(l: Locale, rep: Reputation, level: u8) -> String {
    match notoriety(l, level).filter(|_| rep == Reputation::Bandit) {
        Some(title) => format!("{}  ·  {title}", reputation(l, rep)),
        None => reputation(l, rep).to_owned(),
    }
}

/// `m:ss` below an hour, `h:mm:ss` from there (criminal time reaches two hours).
pub(in crate::game) fn clock(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// "5× Madeira da floresta, 3× Fibra vegetal".
pub(in crate::game) fn goods(l: Locale, goods: &[LootGood]) -> String {
    goods
        .iter()
        .map(|g| format!("{}× {}", g.qty, item_title(l, &g.item_id)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The authority's answer to a recovery, consumption or claim, and whether it is good news.
pub(in crate::game) fn answer(l: Locale, result: LifeResult) -> Option<(&'static str, bool)> {
    Some(match result {
        LifeResult::Ready => return None,
        LifeResult::Applied => (tr(l, "Feito.", "Done."), true),
        LifeResult::Stale | LifeResult::Conflict => (
            tr(
                l,
                "A situação mudou. Confira e tente de novo.",
                "Things changed. Check and try again.",
            ),
            false,
        ),
        LifeResult::NotOwned => (
            tr(
                l,
                "Item ou dinossauro não encontrado.",
                "Item or dinosaur not found.",
            ),
            false,
        ),
        LifeResult::NotNeeded => (
            tr(l, "Já está com a vida cheia.", "Already at full health."),
            false,
        ),
        LifeResult::Cooldown => (
            tr(l, "Aguarde o tempo de recarga.", "Wait for the cooldown."),
            false,
        ),
        LifeResult::InCombat => (tr(l, "Saia do combate.", "Leave combat first."), false),
        LifeResult::Recovering => (tr(l, "Ainda se recuperando.", "Still recovering."), false),
        LifeResult::WrongTarget => (
            tr(
                l,
                "Este item não cura esse corpo.",
                "This item does not heal that body.",
            ),
            false,
        ),
        LifeResult::Unavailable => (
            tr(
                l,
                "Indisponível agora: aproxime-se do balcão.",
                "Unavailable now: step up to the counter.",
            ),
            false,
        ),
        LifeResult::Restricted => (
            tr(
                l,
                "Sua reputação impede este serviço.",
                "Your reputation bars this service.",
            ),
            false,
        ),
        LifeResult::Expired => (
            tr(
                l,
                "O saque voltou para o dono.",
                "The loot went back to its owner.",
            ),
            false,
        ),
        LifeResult::InventoryFull => (tr(l, "Bolsa cheia.", "Your bag is full."), false),
    })
}

/// A refusal that carried no life view (busy, rate limit, lost reply).
pub(in crate::game) fn refusal(l: Locale, code: Option<ResultCode>) -> &'static str {
    match code {
        Some(ResultCode::Busy) => tr(
            l,
            "O servidor está ocupado. Tente de novo.",
            "The server is busy. Try again.",
        ),
        Some(_) => tr(l, "Pedido recusado.", "Request refused."),
        None => tr(
            l,
            "Sem resposta do servidor. Tente de novo.",
            "No reply from the server. Try again.",
        ),
    }
}

/// Why a counter turned the explorer away (ADR-0041 §8, ADR-0063).
pub(in crate::game) fn barred(l: Locale, rep: Reputation) -> &'static str {
    match rep {
        Reputation::Bandit => tr(
            l,
            "Serviço indisponível para Bandidos",
            "Service unavailable to Bandits",
        ),
        Reputation::Fugitive => tr(
            l,
            "Serviço indisponível para Foragidos",
            "Service unavailable to Fugitives",
        ),
        _ => tr(
            l,
            "Serviço indisponível para Forasteiros",
            "Service unavailable to Outsiders",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0041_notoriety_titles_follow_the_streak_levels() {
        let l = Locale::PtBr;
        assert_eq!(notoriety(l, 0), None);
        assert_eq!(notoriety(l, 1), Some("Procurado"));
        assert_eq!(notoriety(l, 2), Some("Perigoso"));
        assert_eq!(notoriety(l, 3), Some("Criminoso habitual"));
        assert_eq!(notoriety(l, 4), Some("Fora da lei"));
        assert_eq!(
            standing(l, Reputation::Bandit, 2),
            "Bandido  ·  Perigoso",
            "a bandit carries its title"
        );
        assert_eq!(standing(l, Reputation::Outsider, 0), "Forasteiro");
    }

    #[test]
    fn criminal_time_reads_minutes_then_hours() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(59), "0:59");
        assert_eq!(clock(600), "10:00");
        assert_eq!(clock(1800), "30:00");
        assert_eq!(clock(7200), "2:00:00");
        assert_eq!(clock(3725), "1:02:05");
    }
}
