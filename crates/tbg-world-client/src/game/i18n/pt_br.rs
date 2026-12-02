//! Portuguese (Brazil) localization table with proper UTF-8 accents.

use super::TextKey;

pub(super) const fn str_for(key: TextKey) -> &'static str {
    match key {
        TextKey::GameTitle => "TBG Origins",
        TextKey::CompassForest => "Floresta",
        TextKey::CompassOutpost => "Outpost",
        TextKey::StatusConnecting => "Conectando",
        TextKey::StatusAwaitingRegion => "Aguardando regiao",
        TextKey::StatusAwaitingBaseline => "Sincronizando",
        TextKey::StatusConnected => "Conectado",
        TextKey::StatusRecovering => "Recuperando visao",
        TextKey::ClosePeerClosed => "Conexão encerrada",
        TextKey::CloseSuperseded => "Outra conexão assumiu este personagem",
        TextKey::CloseCredentialExpired => "Credencial de acesso expirada",
        TextKey::CloseDetached => "Personagem desconectado",
        TextKey::CloseDraining => "Servidor em manutenção",
        TextKey::CloseTimedOut => "Tempo de conexão esgotado",
        TextKey::CloseVersionMismatch => "Versão do cliente/servidor incompatível",
        TextKey::CloseProtocol => "Mensagem inválida do servidor",
        TextKey::CloseBufferFull => "Fila de conexão cheia",
        TextKey::CloseUnavailable => "Servidor indisponível",
        TextKey::AlertReconnect => "Pressione R para reconectar",
        TextKey::AlertOutOfRange => "Alvo fora de alcance",
        TextKey::AlertLoadingModels => "Carregando modelos 3D...",
        TextKey::AlertRegistryFailed => "Registro de assets indisponível",
        TextKey::AlertFallbackActive => "Aviso: modelo substituto ativo",
        TextKey::AlertPassageUnavailable => "Passagem indisponível",
        TextKey::AlertPassageAborted => "Passagem interrompida",
        TextKey::AlertTravelingPrefix => "Viajando para",
        TextKey::DefeatedRespawning => "Derrotado - Renascendo...",
        TextKey::ReloadingSuffix => "Recarregando",
        TextKey::RosterButton => "Personagem [J]",
        TextKey::HelpButton => "H",
        TextKey::SettingsButton => "O",
        TextKey::BagButtonKey => "B",
        TextKey::ControlsHelpBody => {
            "Controles\nWASD / Botão Dir.: Mover\nBotão Esq.: Alvo / Seguir  |  Shift+clique: PvP\nEspaço: Atirar  |  E: Morder\nF: Montar / Desmontar\nB: Bolsa  |  1–6: Armas\nM: Mapa tático  |  G: Casa da Montaria  |  O: Config.\nTab / Shift+Tab: Foco do menu  |  Enter: Escolher\nF6: Foco do Auto-Farm\nF8: Lab Físico  |  F11: Tela Cheia"
        }
        TextKey::TargetFallback => "Alvo",
        TextKey::FormJuvenile => "Jovem",
        TextKey::FormAdult => "Adulto",
        TextKey::FormAlpha => "Alfa",
        TextKey::FormElder => "Ancião",
        TextKey::FormMax => "Máx.",
        TextKey::ProgressOnFoot => "A pé (montaria aguarda)",
        TextKey::BagTitleHunter => "Bolsa de Caçador",
        TextKey::BagTitleExplorer => "Mochila de Explorador",
        TextKey::BagSlotsSuffix => "espaços",
        TextKey::BagEquippedHeader => "ARMA EQUIPADA (1/1)",
        TextKey::BagWeaponsPrompt => "Armas na Bolsa (clique ou 1–6 para equipar)",
        TextKey::BagEmptySlot => "Vazio",
        TextKey::BagDamageLabel => "Dano",
        TextKey::BagRangeLabel => "Alcance",
        TextKey::BagReloadLabel => "Recarga",
        TextKey::StablePrompt => "[G] Casa da Montaria - Trocar Dinossauro",
        TextKey::StableTitle => "CASA DA MONTARIA - ESTÁBULO DO OUTPOST",
        TextKey::StableSubtitle => {
            "Deixe sua montaria atual no cercado e escolha qualquer dinossauro liberado para teste."
        }
        TextKey::StableCloseButton => "Fechar [G]",
        TextKey::StableRoleAgile => "Ágil | Evolução",
        TextKey::StableRoleHeavy => "Lutador Pesado",
        TextKey::StableRoleTank => "Tanque Blindado",
        TextKey::StableSpeedPrefix => "Vel.",
        TextKey::AutoFarmHeader => "AUTO FARM",
        TextKey::AutoFarmActivePrefix => "AUTO:",
        TextKey::SettingsTitle => "CONFIGURAÇÕES",
        TextKey::SettingsClose => "Fechar [Esc]",
        TextKey::SettingsLanguage => "Idioma / Language",
        TextKey::SettingsLangAuto => "Auto",
        TextKey::SettingsLangPt => "Português",
        TextKey::SettingsLangEn => "English",
        TextKey::SettingsMasterVolume => "Volume Geral",
        TextKey::SettingsAmbientVolume => "Música Ambiente",
        TextKey::SettingsSfxVolume => "Efeitos e Dinos",
        TextKey::SettingsVoiceVolume => "Falas do Personagem",
        TextKey::SettingsMuted => "Silenciar Tudo",
        TextKey::SettingsPeriodicBarks => "Falas Periódicas",
        TextKey::SettingsOn => "Ligado",
        TextKey::SettingsOff => "Desligado",
        TextKey::SettingsSavedHint => "Salvo automaticamente para próximas sessões.",
        TextKey::ExplorerPrefix => "Explorador",
        TextKey::ParkedMountPrefix => "Montaria",
        TextKey::OnFootTag => "A pé",
        TextKey::FollowingHint => "Seguindo · WASD / Esc para soltar",
        TextKey::NearbyPlayersSuffix => "online por perto",
        TextKey::LauncherSubtitle => "Posto do Explorador · Floresta Ancestral",
        TextKey::LauncherPlayOnline => "Entrar no mundo",
        TextKey::LauncherOfflineTraining => "Treino offline de raptor",
        TextKey::LauncherQuit => "Sair",
        TextKey::LauncherCredentialFound => "Sessão encontrada. Pressione Enter para jogar.",
        TextKey::LauncherNoCredential => {
            "Abra Conta do explorador [A], baixe a sessão e solte o arquivo aqui."
        }
        TextKey::LauncherNeedCredentialToPlay => {
            "Baixe a sessão em Conta do explorador [A] e solte o arquivo aqui."
        }
        TextKey::LauncherServerPrefix => "Servidor",
        TextKey::LauncherFailedStart => "Não foi possível iniciar o modo escolhido.",
    }
}
