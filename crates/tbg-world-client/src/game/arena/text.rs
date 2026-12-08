//! Ancestral Arena wording (`ADR-0070`): the outcome of each request, the explorer's standing
//! and bout clocks, in Portuguese and English. Pure functions; no ECS access.

use tbg_world_protocol::{ArenaBoutRow, ArenaResult, ArenaView};

use crate::game::{hunter_bag::tr, i18n::Locale};

/// The line under the header for the request a view answers; `None` for pushed views.
pub(super) fn result(l: Locale, result: ArenaResult) -> Option<(&'static str, bool)> {
    let line = match result {
        ArenaResult::Ready => return None,
        ArenaResult::Applied => (tr(l, "Feito.", "Done."), true),
        ArenaResult::NoArena => (
            tr(
                l,
                "Não há arena nesta região.",
                "There is no arena in this region.",
            ),
            false,
        ),
        ArenaResult::NotHere => (
            tr(
                l,
                "Aproxime-se da areia para entrar.",
                "Walk up to the sand to enter.",
            ),
            false,
        ),
        ArenaResult::InCombat => (
            tr(
                l,
                "Saia do combate antes de entrar na arena.",
                "Break off your fight before entering the arena.",
            ),
            false,
        ),
        ArenaResult::Busy => (
            tr(
                l,
                "Você já está em um combate da arena.",
                "You are already in an arena fight.",
            ),
            false,
        ),
        ArenaResult::Cooldown => (
            tr(
                l,
                "Recupere o fôlego antes de voltar à areia.",
                "Catch your breath before returning to the sand.",
            ),
            false,
        ),
        ArenaResult::Fugitive => (
            tr(
                l,
                "Fugitivos não lutam na arena. Seus crimes continuam valendo.",
                "Fugitives do not fight in the arena. Your crimes still stand.",
            ),
            false,
        ),
        ArenaResult::InvitesOff => (
            tr(
                l,
                "Este explorador não está aceitando desafios.",
                "This explorer is not taking challenges.",
            ),
            false,
        ),
        ArenaResult::UnknownInvite => (
            tr(
                l,
                "Este desafio não existe mais.",
                "This challenge no longer exists.",
            ),
            false,
        ),
        ArenaResult::Capacity => (
            tr(
                l,
                "A arena está cheia. Tente em instantes.",
                "The arena is full. Try again shortly.",
            ),
            false,
        ),
        ArenaResult::InvalidSides => (
            tr(
                l,
                "Os lados não são válidos para este combate.",
                "These sides are not valid for this bout.",
            ),
            false,
        ),
        ArenaResult::NoParty => (
            tr(
                l,
                "Lutas em grupo pedem um bando liderado por cada desafiante.",
                "Group bouts need a party led by each challenger.",
            ),
            false,
        ),
        ArenaResult::Unavailable => (
            tr(
                l,
                "A arena não está disponível agora.",
                "The arena is not available right now.",
            ),
            false,
        ),
    };
    Some(line)
}

/// `m:ss` for bout and cooldown clocks.
pub(super) fn clock(seconds: u16) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The explorer's standing in one short line.
pub(super) fn standing(l: Locale, view: &ArenaView) -> String {
    if let Some((bout, _)) = view.bout {
        let row = view.bouts.iter().find(|b| b.bout == bout);
        return match row {
            Some(b) if !b.live => format!(
                "{} {}",
                tr(l, "Prepare-se · gongo em", "Get ready · gong in"),
                clock(b.seconds_left)
            ),
            Some(b) => format!("{} · {}", kind(l, b.group), clock(b.seconds_left)),
            None => kind(l, false).to_owned(),
        };
    }
    if view.entrant {
        return tr(l, "Combate livre na areia", "Free combat on the sand").to_owned();
    }
    if view.cooldown_seconds > 0 {
        return format!(
            "{} {}",
            tr(l, "Retorno à areia em", "Back to the sand in"),
            clock(view.cooldown_seconds)
        );
    }
    if view.clearance_seconds > 0 {
        return format!(
            "{} {}",
            tr(l, "Liberado para entrar por", "Cleared to enter for"),
            clock(view.clearance_seconds)
        );
    }
    tr(l, "Área de preparação", "Preparation grounds").to_owned()
}

pub(super) fn kind(l: Locale, group: bool) -> &'static str {
    if group {
        tr(l, "Luta em grupo", "Group bout")
    } else {
        tr(l, "Duelo", "Duel")
    }
}

/// "Name, Name vs Name" for a bout card; knocked fighters are marked.
pub(super) fn sides(bout: &ArenaBoutRow) -> String {
    let side = |i: usize| {
        bout.sides[i]
            .iter()
            .map(|f| {
                if f.knocked {
                    format!("{} ✕", f.name)
                } else {
                    f.name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!("{}  vs  {}", side(0), side(1))
}

/// The record line: wins, losses, draws and knockouts dealt in bouts.
pub(super) fn record(l: Locale, view: &ArenaView) -> String {
    let r = view.record;
    format!(
        "{} {}  ·  {} {}  ·  {} {}  ·  {} {}",
        tr(l, "Vitórias", "Wins"),
        r.wins,
        tr(l, "Derrotas", "Losses"),
        r.losses,
        tr(l, "Empates", "Draws"),
        r.draws,
        tr(l, "Nocautes", "Knockouts"),
        r.knockouts
    )
}

#[cfg(test)]
mod tests {
    //! ADR-0070: every refusal names a reason and the clocks read as minutes and seconds.

    use super::*;

    #[test]
    fn adr0070_refusals_are_explained_and_pushes_are_silent() {
        assert!(result(Locale::PtBr, ArenaResult::Ready).is_none());
        assert_eq!(
            result(Locale::EnUs, ArenaResult::Applied).map(|r| r.1),
            Some(true)
        );
        for refused in [
            ArenaResult::NoArena,
            ArenaResult::NotHere,
            ArenaResult::InCombat,
            ArenaResult::Busy,
            ArenaResult::Cooldown,
            ArenaResult::Fugitive,
            ArenaResult::InvitesOff,
            ArenaResult::UnknownInvite,
            ArenaResult::Capacity,
            ArenaResult::InvalidSides,
            ArenaResult::NoParty,
            ArenaResult::Unavailable,
        ] {
            let (pt, good) = result(Locale::PtBr, refused).unwrap();
            assert!(!good && !pt.is_empty());
        }
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(95), "1:35");
    }
}
