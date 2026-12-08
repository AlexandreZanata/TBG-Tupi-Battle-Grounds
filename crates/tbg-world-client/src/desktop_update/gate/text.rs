//! Wording of the update notice, in both languages, for each reason it can open.

use super::Notice;
use crate::game::i18n::Locale;

fn pick(locale: Locale, pt: &'static str, en: &'static str) -> &'static str {
    match locale {
        Locale::PtBr => pt,
        Locale::EnUs => en,
    }
}

pub(super) fn title(locale: Locale, notice: Notice) -> &'static str {
    match notice {
        Notice::Required => pick(locale, "Atualização necessária", "Update required"),
        _ => pick(locale, "Nova versão disponível", "New version available"),
    }
}

/// `latest`: the check found nothing newer, so the player's copy is already the newest one.
pub(super) fn body(locale: Locale, notice: Notice, latest: bool) -> &'static str {
    match (notice, latest) {
        (Notice::Required, false) => pick(
            locale,
            "Esta versão do jogo não conversa mais com o servidor. Baixe a versão mais recente para voltar à expedição.",
            "This version of the game can no longer talk to the server. Download the latest version to return to the expedition.",
        ),
        (Notice::Required, true) => pick(
            locale,
            "Você já está na versão mais recente publicada, mas o servidor ainda não aceita esta versão. Tente reconectar em alguns minutos.",
            "You already have the newest published version, but the server does not accept it yet. Try reconnecting in a few minutes.",
        ),
        _ => pick(
            locale,
            "O servidor oficial já usa uma versão mais nova. Atualize antes de entrar para não cair na tela de incompatibilidade.",
            "The official server already runs a newer version. Update before you enter so you do not hit the incompatibility screen.",
        ),
    }
}

pub(super) fn secondary(locale: Locale, notice: Notice) -> &'static str {
    match notice {
        Notice::Required => pick(locale, "Sair do jogo", "Quit game"),
        _ => pick(locale, "Agora não", "Not now"),
    }
}

/// The key hints under the buttons.
pub(super) fn hint(locale: Locale, notice: Notice) -> &'static str {
    match notice {
        Notice::Required => pick(
            locale,
            "R reconecta  ·  Enter avança a atualização",
            "R reconnects  ·  Enter advances the update",
        ),
        _ => pick(
            locale,
            "Esc fecha  ·  Enter avança a atualização",
            "Esc closes  ·  Enter advances the update",
        ),
    }
}

pub(super) fn footnote(locale: Locale) -> &'static str {
    pick(
        locale,
        "O pacote vem do GitHub Releases e é conferido por SHA-256 antes de instalar.",
        "The package comes from GitHub Releases and is checked by SHA-256 before it installs.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Notice; 2] = [Notice::Available, Notice::Required];

    #[test]
    fn every_notice_has_distinct_text_in_both_languages() {
        for notice in ALL {
            for latest in [false, true] {
                let (pt, en) = (
                    body(Locale::PtBr, notice, latest),
                    body(Locale::EnUs, notice, latest),
                );
                assert!(!pt.is_empty() && !en.is_empty() && pt != en);
            }
            for words in [title, secondary, hint] {
                let (pt, en) = (words(Locale::PtBr, notice), words(Locale::EnUs, notice));
                assert!(!pt.is_empty() && !en.is_empty() && pt != en);
            }
        }
        assert_ne!(footnote(Locale::PtBr), footnote(Locale::EnUs));
    }

    #[test]
    fn a_required_update_never_offers_to_dismiss() {
        for locale in [Locale::PtBr, Locale::EnUs] {
            assert_ne!(
                secondary(locale, Notice::Required),
                secondary(locale, Notice::Available)
            );
        }
    }
}
