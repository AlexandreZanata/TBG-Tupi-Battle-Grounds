//! Bilingual labels for the catalog's enumerations: difficulty, risk notice (C-R02), category and
//! repeat period. Unknown values fall back to the raw id instead of failing.

use crate::game::{hunter_bag::tr, i18n::Locale};

pub(in crate::game) fn difficulty(l: Locale, id: &str) -> &str {
    match id {
        "trivial" => tr(l, "Trivial", "Trivial"),
        "easy" => tr(l, "Fácil", "Easy"),
        "normal" => tr(l, "Normal", "Normal"),
        "hard" => tr(l, "Difícil", "Hard"),
        "elite" => tr(l, "Elite", "Elite"),
        "legendary" => tr(l, "Lendária", "Legendary"),
        other => other,
    }
}

/// The short risk label and the notice shown before acceptance (`ADR-0067` C-R02).
pub(in crate::game) fn risk(l: Locale, id: &str) -> (&str, &str) {
    match id {
        "wild" => (
            tr(l, "Selvagem", "Wild"),
            tr(
                l,
                "Fauna hostil fora das cidades. Prepare montaria e munição.",
                "Hostile fauna outside the cities. Prepare your mount and ammunition.",
            ),
        ),
        "lawless" => (
            tr(l, "Sem lei", "Lawless"),
            tr(
                l,
                "Zona vermelha: outros exploradores podem atacar e saquear você.",
                "Red zone: other explorers may attack and loot you.",
            ),
        ),
        "competitive" => (
            tr(l, "Disputada", "Contested"),
            tr(
                l,
                "Objetivo disputado: outros exploradores também podem buscá-lo.",
                "Contested objective: other explorers may race you for it.",
            ),
        ),
        _ => (
            tr(l, "Segura", "Safe"),
            tr(l, "Sem riscos conhecidos.", "No known risks."),
        ),
    }
}

/// Whether the risk deserves a warning tint.
pub(in crate::game) fn risky(id: &str) -> bool {
    matches!(id, "lawless" | "competitive")
}

pub(in crate::game) fn category(l: Locale, id: &str) -> &str {
    match id {
        "main" => tr(l, "Campanha", "Campaign"),
        "side" => tr(l, "Secundária", "Side"),
        "daily" => tr(l, "Contrato diário", "Daily contract"),
        "weekly" => tr(l, "Contrato semanal", "Weekly contract"),
        "regional" => tr(l, "Regional", "Regional"),
        "trust" => tr(l, "Confiança", "Trust"),
        "emergent" => tr(l, "Emergente", "Emergent"),
        "cooperative" => tr(l, "Cooperativa", "Cooperative"),
        "competitive" => tr(l, "Competitiva", "Competitive"),
        "justice" => tr(l, "Justiça", "Justice"),
        "legendary" => tr(l, "Lendária", "Legendary"),
        other => other,
    }
}

pub(in crate::game) fn repeat(l: Locale, id: &str) -> &str {
    match id {
        "daily" => tr(l, "Diário", "Daily"),
        "weekly" => tr(l, "Semanal", "Weekly"),
        _ => tr(l, "Única", "One-time"),
    }
}

/// Why the authority refused the last request, if it did.
pub(in crate::game) fn refusal(
    l: Locale,
    result: tbg_world_protocol::ChronicleResult,
) -> Option<&'static str> {
    use tbg_world_protocol::ChronicleResult as R;
    Some(match result {
        R::Ready | R::Applied => return None,
        R::Stale | R::Conflict => tr(
            l,
            "O diário mudou. Tente de novo.",
            "Your journal changed. Try again.",
        ),
        R::Locked | R::NotOffered => tr(
            l,
            "Esta missão ainda não está disponível.",
            "This quest is not available yet.",
        ),
        R::AlreadyActive => tr(
            l,
            "Você já aceitou esta missão.",
            "You already took this quest.",
        ),
        R::AlreadyDone => tr(l, "Missão já concluída.", "Quest already completed."),
        R::NotReady => tr(
            l,
            "Ainda faltam objetivos.",
            "Some objectives are still open.",
        ),
        R::NotActive => tr(
            l,
            "Esta missão não está ativa.",
            "This quest is not active.",
        ),
        R::NotAbandonable => tr(
            l,
            "Esta missão não pode ser abandonada.",
            "This quest cannot be abandoned.",
        ),
        R::TooFar => tr(
            l,
            "Aproxime-se de quem recebe a missão.",
            "Step up to the quest's recipient.",
        ),
        R::MissingItems => tr(
            l,
            "Faltam itens na bolsa para a entrega.",
            "Your bag lacks the items to deliver.",
        ),
        R::InventoryFull => tr(
            l,
            "Bolsa cheia: libere espaço para a recompensa.",
            "Bag full: make room for the reward.",
        ),
        R::TooMany => tr(
            l,
            "Missões abertas demais. Conclua ou abandone uma.",
            "Too many open quests. Finish or abandon one.",
        ),
        R::UnknownTarget | R::Unavailable => {
            tr(l, "Indisponível no momento.", "Unavailable right now.")
        }
    })
}
