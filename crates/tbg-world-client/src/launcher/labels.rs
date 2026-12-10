//! Portuguese and English text for the desktop account pages and account-service responses.

use super::{
    account::wording as w,
    api::Problem,
    form::{Field, Notice, Page, SystemError},
};
use crate::game::i18n::Locale;

pub(super) fn title(page: Page, l: Locale) -> &'static str {
    match page {
        Page::Home => w(l, "Main menu", "Menu principal"),
        Page::Settings => w(l, "Settings", "Configurações"),
        Page::Login | Page::KeyLogin => w(l, "Sign in", "Entrar"),
        Page::Register | Page::KeyRegister => w(l, "Create an explorer", "Criar explorador"),
        Page::Verify => w(l, "Confirm your email", "Confirmar e-mail"),
        Page::Forgot => w(l, "Recover your account", "Recuperar conta"),
        Page::Reset => w(l, "Choose a new password", "Redefinir senha"),
        Page::Session => w(l, "Explorer account", "Conta do explorador"),
        Page::PublicIdentity => w(l, "Public profile", "Perfil público"),
        Page::OnboardExplorer => w(l, "Create your explorer", "Crie seu explorador"),
        Page::OnboardMount => w(l, "Your first dinosaur", "Seu primeiro dinossauro"),
        Page::OnboardWeapon => w(l, "Your first weapon", "Sua primeira arma"),
        Page::OnboardConfirm => w(l, "Confirm your explorer", "Confirme seu explorador"),
        Page::OnboardReceipt => w(l, "Your explorer is ready", "Seu explorador está pronto"),
    }
}
pub(super) fn hint(page: Page, l: Locale) -> &'static str {
    match page {
        Page::Register => w(
            l,
            "Choose your character and a password of at least 12 characters.",
            "Escolha seu personagem e uma senha de pelo menos 12 caracteres.",
        ),
        Page::KeyRegister => w(
            l,
            "Keep a private copy of this key. It is how you sign in and recover this account.",
            "Guarde uma cópia privada desta chave. Ela dá acesso à conta e permite recuperá-la.",
        ),
        Page::Verify => w(
            l,
            "Paste the link or code from the message and enter your registration password.",
            "Cole o link ou código da mensagem e digite a senha usada no cadastro.",
        ),
        Page::Forgot => w(
            l,
            "Enter the email you registered with to request a recovery link.",
            "Informe o e-mail usado no cadastro para solicitar o link de recuperação.",
        ),
        Page::Reset => w(
            l,
            "Paste the recovery link or code and choose a password of at least 12 characters.",
            "Cole o link ou código de recuperação e escolha uma senha com pelo menos 12 caracteres.",
        ),
        Page::Session => w(
            l,
            "This device has a saved game session.",
            "Há uma sessão de jogo salva neste dispositivo.",
        ),
        Page::OnboardExplorer => w(
            l,
            "Shape who you will be. Looks never change your strength or speed.",
            "Molde quem você será. A aparência nunca muda sua força ou velocidade.",
        ),
        Page::OnboardMount => w(
            l,
            "Choose the dinosaur that will accompany you from the start.",
            "Escolha o dinossauro que acompanhará você desde o início.",
        ),
        Page::OnboardWeapon => w(
            l,
            "Choose the weapon you will carry.",
            "Escolha a arma que você levará.",
        ),
        Page::OnboardConfirm => w(
            l,
            "Review your choices. The server creates your explorer once.",
            "Revise suas escolhas. O servidor cria seu explorador uma única vez.",
        ),
        Page::OnboardReceipt => w(
            l,
            "The server generated your dinosaur. This record is permanent.",
            "O servidor gerou seu dinossauro. Este registro é permanente.",
        ),
        _ => "",
    }
}
/// Title and hint of the creator when it runs as an existing explorer's one-time customization.
pub(super) fn customization(l: Locale) -> (&'static str, &'static str) {
    (
        w(l, "Customize your explorer", "Personalize seu explorador"),
        w(
            l,
            "Once only: your look changes, nothing else does.",
            "Uma única vez: muda a aparência, e nada mais.",
        ),
    )
}
pub(super) fn field(f: Field, l: Locale) -> &'static str {
    match f {
        Field::Email => w(l, "Email", "E-mail"),
        Field::Password => w(l, "Password", "Senha"),
        Field::Confirm => w(l, "Confirm password", "Confirmar senha"),
        Field::Key => w(l, "Explorer key", "Chave do explorador"),
        Field::Proof => w(l, "Link or code from the email", "Link ou código do e-mail"),
        Field::DisplayName => w(l, "Public name", "Nome público"),
        Field::PlayerId => w(l, "Player ID", "ID de jogador"),
    }
}
pub(super) fn notice(n: Notice, l: Locale) -> &'static str {
    match n {
        Notice::None => "",
        Notice::Enter => w(
            l,
            "Sign in to play online.",
            "Entre na sua conta para jogar online.",
        ),
        Notice::Saved => w(
            l,
            "Session saved. Your explorer is ready to play.",
            "Sessão salva. Seu explorador já pode entrar no mundo.",
        ),
        Notice::IdentitySaved => w(l, "Public profile saved.", "Perfil público salvo."),
        Notice::MailSent => w(
            l,
            "If this address is eligible, a link will arrive by email. It lasts 15 minutes.",
            "Se esse endereço estiver apto, o link chegará por e-mail. Ele vale por 15 minutos.",
        ),
        Notice::Verified => w(
            l,
            "Email confirmed. Sign in to enter the world.",
            "E-mail confirmado. Entre na conta para jogar.",
        ),
        Notice::ConfirmEmail => w(
            l,
            "Almost there: we emailed you a link. Open it to confirm your account, then press Sign in here.",
            "Quase lá: enviamos um link para o seu e-mail. Abra-o para confirmar a conta e depois clique em Entrar aqui.",
        ),
        Notice::ConfirmFirst => w(
            l,
            "Your account is not confirmed yet. Open the link we emailed you (check spam too), then press Sign in again.",
            "Sua conta ainda não foi confirmada. Abra o link enviado ao seu e-mail (veja também o spam) e clique em Entrar de novo.",
        ),
        Notice::Reset => w(
            l,
            "Password updated. Sign in with your new password.",
            "Senha atualizada. Entre com a nova senha.",
        ),
        Notice::Out => w(
            l,
            "You have signed out on this device.",
            "Você saiu da conta neste dispositivo.",
        ),
        Notice::Copied => w(
            l,
            "Key copied. Save it somewhere private.",
            "Chave copiada. Guarde-a em local privado.",
        ),
        Notice::Imported => w(
            l,
            "Session imported. You can enter the world.",
            "Sessão importada. Você já pode entrar no mundo.",
        ),
        Notice::BadImport => w(
            l,
            "Drop a valid .token session file.",
            "Arraste um arquivo de sessão .token válido.",
        ),
        Notice::Expired => w(
            l,
            "This session has expired or was revoked. Sign in again.",
            "A sessão expirou ou foi revogada. Entre novamente.",
        ),
        Notice::Web => w(
            l,
            "The web portal is open. You can also continue here.",
            "O portal web foi aberto. Você também pode continuar aqui.",
        ),
        Notice::Reauth => w(
            l,
            "Sign in once more to confirm your explorer.",
            "Entre novamente para confirmar seu explorador.",
        ),
        Notice::Refused => w(
            l,
            "The server did not accept these choices. Review them or sign in again.",
            "O servidor não aceitou essas escolhas. Revise-as ou entre novamente.",
        ),
        Notice::Failure(p) | Notice::System(p, _) => match p {
            Problem::Invalid => w(
                l,
                "Check the form and try again.",
                "Confira os campos e tente novamente.",
            ),
            Problem::Denied => w(
                l,
                "The details or confirmation code were not accepted.",
                "Os dados ou o código de confirmação não foram aceitos.",
            ),
            Problem::Rate => w(
                l,
                "Too many attempts. Wait a minute and try again.",
                "Muitas tentativas. Aguarde um minuto e tente novamente.",
            ),
            Problem::Timeout => w(
                l,
                "The server took too long to respond. Try again.",
                "O servidor demorou para responder. Tente novamente.",
            ),
            Problem::Offline => w(
                l,
                "Could not reach the account service. Try again.",
                "Não foi possível acessar o serviço de contas. Tente novamente.",
            ),
            Problem::Storage => w(
                l,
                "Could not access the private session file.",
                "Não foi possível acessar o arquivo privado da sessão.",
            ),
            Problem::Launch => w(
                l,
                "Could not start the game. An antivirus may have blocked tbg-world-client.",
                "Não foi possível abrir o jogo. Um antivírus pode ter bloqueado o tbg-world-client.",
            ),
            Problem::Key => w(
                l,
                "The explorer key must contain 64 hexadecimal characters.",
                "A chave do explorador deve conter 64 caracteres hexadecimais.",
            ),
            Problem::Proof => w(
                l,
                "Paste the complete link for this action, or its 64-character code.",
                "Cole o link completo desta ação ou seu código de 64 caracteres.",
            ),
            Problem::Email => w(
                l,
                "Enter a valid email address.",
                "Informe um endereço de e-mail válido.",
            ),
            Problem::Password => w(
                l,
                "Use at least 12 characters and at most 128 UTF-8 bytes.",
                "Use pelo menos 12 caracteres e no máximo 128 bytes UTF-8.",
            ),
            Problem::Confirm => w(
                l,
                "The passwords do not match.",
                "As senhas são diferentes.",
            ),
            Problem::Backup => w(
                l,
                "Save your key and confirm that you have a copy.",
                "Guarde a chave e confirme que você tem uma cópia.",
            ),
            Problem::DisplayName => w(
                l,
                "Enter a public name with 2 to 32 characters.",
                "Digite um nome público de 2 a 32 caracteres.",
            ),
            Problem::PlayerId => w(
                l,
                "Use 3 to 24 characters for your player ID. Start with an unaccented letter or a number. You can also use hyphens and underscores.",
                "Use de 3 a 24 caracteres no ID. Comece com letra sem acento ou número. Você também pode usar hífen e sublinhado.",
            ),
            Problem::PlayerIdTaken => w(
                l,
                "This player ID is already in use. Choose a different one.",
                "Este ID de jogador já está em uso. Escolha outro.",
            ),
        },
    }
}

/// The operating system's reason under a failed file or process step (code, then its meaning).
pub(super) fn system_reason(error: SystemError, l: Locale) -> String {
    use std::io::ErrorKind as Kind;
    let meaning = match (error.kind, error.code) {
        // Windows: 32 sharing violation, 33 lock violation.
        (_, Some(32 | 33)) if cfg!(windows) => w(
            l,
            "the file is in use by another program",
            "o arquivo está em uso por outro programa",
        ),
        (Kind::PermissionDenied, _) => w(l, "access denied", "acesso negado"),
        (Kind::NotFound, _) => w(l, "not found", "não encontrado"),
        (Kind::ReadOnlyFilesystem, _) => w(l, "read-only disk", "disco somente leitura"),
        (Kind::StorageFull, _) => w(l, "disk full", "disco cheio"),
        (Kind::ResourceBusy, _) => w(l, "in use", "em uso"),
        _ => w(l, "system error", "erro do sistema"),
    };
    let label = w(l, "System reason", "Motivo do sistema");
    match error.code {
        Some(code) => format!("{label}: {meaning} ({} {code}).", w(l, "code", "código")),
        None => format!("{label}: {meaning}."),
    }
}

#[cfg(test)]
mod system_reason_tests {
    use super::*;

    #[test]
    fn c010_i03_the_reason_names_the_code_and_never_a_path() {
        let denied = SystemError {
            kind: std::io::ErrorKind::PermissionDenied,
            code: Some(5),
        };
        assert_eq!(
            system_reason(denied, Locale::PtBr),
            "Motivo do sistema: acesso negado (código 5)."
        );
        assert_eq!(
            system_reason(denied, Locale::EnUs),
            "System reason: access denied (code 5)."
        );
        let unknown = SystemError {
            kind: std::io::ErrorKind::Other,
            code: None,
        };
        assert_eq!(
            system_reason(unknown, Locale::PtBr),
            "Motivo do sistema: erro do sistema."
        );
    }

    #[test]
    fn c010_i03_a_failed_launch_says_so() {
        let launch = notice(Notice::Failure(Problem::Launch), Locale::PtBr);
        assert!(launch.starts_with("Não foi possível abrir o jogo."));
        let storage = notice(Notice::Failure(Problem::Storage), Locale::PtBr);
        assert_ne!(launch, storage);
    }
}
