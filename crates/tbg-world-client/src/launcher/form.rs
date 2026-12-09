//! Native account pages, bounded editable values and request validation shared by mouse and keyboard.

use super::{
    account,
    api::{Job, Problem, origin},
    onboarding,
};
use bevy::prelude::Resource;
use serde_json::{Value, json};
use tbg_world_core::{PlayerIdentity, PlayerIdentityError, suggest_player_id};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Home,
    Settings,
    Login,
    KeyLogin,
    Register,
    KeyRegister,
    Verify,
    Forgot,
    Reset,
    Session,
    PublicIdentity,
    /// ADR-0035 onboarding: the permanent human, the starter dinosaur, the starter weapon,
    /// the confirmation and the receipt the server returns. The human is made in the ADR-0047
    /// character creator, whose tabs live on this one page.
    OnboardExplorer,
    OnboardMount,
    OnboardWeapon,
    OnboardConfirm,
    OnboardReceipt,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Email,
    Password,
    Confirm,
    Key,
    Proof,
    DisplayName,
    PlayerId,
}
impl Field {
    pub(super) fn secret(self) -> bool {
        matches!(
            self,
            Self::Password | Self::Confirm | Self::Key | Self::Proof
        )
    }
    fn max_bytes(self) -> usize {
        match self {
            Self::Email => 254,
            Self::Password | Self::Confirm => 128,
            Self::Key => 64,
            Self::Proof => 512,
            Self::DisplayName => 32 * 4,
            Self::PlayerId => 24,
        }
    }
}
impl Page {
    pub(super) fn fields(self) -> &'static [Field] {
        use Field::*;
        match self {
            Self::Login => &[Email, Password],
            Self::Register => &[DisplayName, PlayerId, Email, Password, Confirm],
            Self::KeyRegister | Self::PublicIdentity => &[DisplayName, PlayerId],
            Self::KeyLogin => &[Key],
            Self::Verify => &[Proof, Password],
            Self::Forgot => &[Email],
            Self::Reset => &[Proof, Password, Confirm],
            Self::Home
            | Self::Settings
            | Self::Session
            | Self::OnboardExplorer
            | Self::OnboardMount
            | Self::OnboardWeapon
            | Self::OnboardConfirm
            | Self::OnboardReceipt => &[],
        }
    }
    pub(super) fn signup(self) -> bool {
        matches!(self, Self::Register | Self::KeyRegister)
    }
    pub(super) fn onboarding(self) -> bool {
        matches!(
            self,
            Self::OnboardExplorer
                | Self::OnboardMount
                | Self::OnboardWeapon
                | Self::OnboardConfirm
                | Self::OnboardReceipt
        )
    }
}

#[derive(Clone, Default)]
pub(super) struct Editor {
    pub(super) value: String,
    pub(super) caret: usize,
    pub(super) anchor: usize,
}
impl Editor {
    fn with_value(value: String) -> Self {
        let end = value.len();
        Self {
            value,
            caret: end,
            anchor: end,
        }
    }

    fn selected(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
    pub(super) fn all(&mut self) {
        self.anchor = 0;
        self.caret = self.value.len();
    }
    fn before(&self) -> usize {
        self.value[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn after(&self) -> usize {
        self.caret
            + self.value[self.caret..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }
    pub(super) fn step(&mut self, right: bool, extend: bool) {
        let range = self.selected();
        let next = if !extend && !range.is_empty() {
            if right { range.end } else { range.start }
        } else if right {
            self.after()
        } else {
            self.before()
        };
        self.move_to(next, extend);
    }
    pub(super) fn move_to(&mut self, next: usize, extend: bool) {
        self.caret = next;
        if !extend {
            self.anchor = next;
        }
    }
    pub(super) fn erase(&mut self, forward: bool) -> bool {
        if self.anchor == self.caret {
            self.anchor = if forward { self.after() } else { self.before() };
        }
        self.anchor != self.caret && self.replace("", usize::MAX)
    }
    pub(super) fn replace(&mut self, text: &str, limit: usize) -> bool {
        let range = self.selected();
        if text.chars().any(char::is_control) || self.value.len() - range.len() + text.len() > limit
        {
            return false;
        }
        self.value.replace_range(range.clone(), text);
        self.move_to(range.start + text.len(), false);
        true
    }
    pub(super) fn insert(&mut self, text: &str, field: Field) -> bool {
        self.replace(text, field.max_bytes())
    }
    pub(super) fn shown(&self, field: Field, reveal: bool, focus: bool) -> String {
        let display = |s: &str| {
            if field.secret() && !reveal {
                "•".repeat(s.chars().count())
            } else {
                s.to_owned()
            }
        };
        if !focus {
            return display(&self.value);
        }
        let selection = self.selected();
        if selection.is_empty() {
            format!(
                "{}│{}",
                display(&self.value[..self.caret]),
                display(&self.value[self.caret..])
            )
        } else {
            format!(
                "{}[{}]{}",
                display(&self.value[..selection.start]),
                display(&self.value[selection.clone()]),
                display(&self.value[selection.end..])
            )
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Notice {
    None,
    Enter,
    Saved,
    IdentitySaved,
    MailSent,
    Verified,
    /// A registration is waiting for its emailed link to be opened.
    ConfirmEmail,
    /// Sign-in was refused right after a registration: most likely the link is not opened yet.
    ConfirmFirst,
    Reset,
    Out,
    Copied,
    Imported,
    BadImport,
    Expired,
    Web,
    /// A saved session does not name its character, so onboarding cannot be checked yet.
    Reauth,
    /// The account service refused the onboarding choices or the session.
    Refused,
    Failure(Problem),
    /// A file or process step failed; the operating system's reason is shown with the problem.
    System(Problem, SystemError),
}

/// The operating system's reason for a failed file or process step, small enough to travel in a
/// `Notice`, so a player's screenshot names it. It never holds a path or a session value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SystemError {
    pub(super) kind: std::io::ErrorKind,
    pub(super) code: Option<i32>,
}
impl From<&std::io::Error> for SystemError {
    fn from(error: &std::io::Error) -> Self {
        Self {
            kind: error.kind(),
            code: error.raw_os_error(),
        }
    }
}
#[derive(Resource)]
pub(crate) struct Form {
    pub(super) keyboard: Option<super::Choice>,
    pub(super) page: Page,
    pub(super) focus: Option<Field>,
    pub(super) editors: [Editor; 7],
    player_id_edited: bool,
    pub(super) appearance: usize,
    pub(super) generated: String,
    pub(super) backed_up: bool,
    pub(super) reveal: bool,
    pub(super) mail: Option<bool>,
    pub(super) notice: Notice,
    pub(super) version: u64,
    pub(super) play_after: bool,
    pub(super) signed_in: bool,
    pub(super) onboarding: onboarding::Draft,
    /// A registration from this launcher awaits its emailed confirmation link.
    pub(super) awaiting_confirmation: bool,
}
impl Form {
    pub(super) fn new(signed_in: bool) -> Self {
        Self {
            page: Page::Home,
            keyboard: None,
            focus: None,
            editors: Default::default(),
            player_id_edited: false,
            appearance: 0,
            generated: String::new(),
            backed_up: false,
            reveal: false,
            mail: None,
            notice: Notice::None,
            version: 1,
            play_after: false,
            signed_in,
            onboarding: onboarding::Draft::default(),
            awaiting_confirmation: false,
        }
    }
    pub(super) fn open(&mut self, page: Page) {
        for field in [Field::Key, Field::Password, Field::Confirm, Field::Proof] {
            self.editors[field as usize] = Editor::default();
        }
        if (page.signup() && !self.page.signup()) || page == Page::PublicIdentity {
            self.load_identity(None);
        }
        self.generated.clear();
        self.backed_up = false;
        self.reveal = false;
        self.notice = Notice::None;
        self.page = page;
        self.keyboard = None;
        self.focus = page.fields().first().copied();
        if page == Page::KeyRegister {
            match account::fresh_key() {
                Ok(key) => self.generated = key,
                Err(_) => self.notice = Notice::Failure(Problem::Offline),
            }
        }
        self.changed();
    }
    pub(super) fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
    }
    pub(super) fn input(&mut self) -> Option<(&mut Editor, Field)> {
        let f = self.focus?;
        Some((&mut self.editors[f as usize], f))
    }
    pub(super) fn field(&self, f: Field) -> &str {
        &self.editors[f as usize].value
    }
    pub(super) fn field_edited(&mut self, field: Field) {
        match field {
            Field::DisplayName if !self.player_id_edited => self.use_suggested_player_id(),
            Field::PlayerId => self.player_id_edited = true,
            _ => {}
        }
        if matches!(field, Field::DisplayName | Field::PlayerId)
            && matches!(
                self.notice,
                Notice::Failure(Problem::DisplayName | Problem::PlayerId | Problem::PlayerIdTaken)
            )
        {
            self.notice = Notice::None;
            self.changed();
        }
    }

    pub(super) fn use_suggested_player_id(&mut self) {
        self.player_id_edited = false;
        let name = self.field(Field::DisplayName);
        let suggested = if name.trim().is_empty() {
            String::new()
        } else {
            suggest_player_id(name)
        };
        self.editors[Field::PlayerId as usize] = Editor::with_value(suggested);
    }

    pub(super) fn load_identity(&mut self, identity: Option<PlayerIdentity>) {
        self.player_id_edited = identity.is_some();
        let (display_name, player_id) = identity
            .map(|identity| (identity.display_name, identity.player_id))
            .unwrap_or_default();
        self.editors[Field::DisplayName as usize] = Editor::with_value(display_name);
        self.editors[Field::PlayerId as usize] = Editor::with_value(player_id);
    }

    pub(super) fn identity(&self) -> Result<PlayerIdentity, Problem> {
        PlayerIdentity::new(self.field(Field::DisplayName), self.field(Field::PlayerId)).map_err(
            |error| match error {
                PlayerIdentityError::DisplayName => Problem::DisplayName,
                PlayerIdentityError::PlayerId => Problem::PlayerId,
            },
        )
    }

    pub(super) fn show_problem(&mut self, problem: Problem) {
        let field = match problem {
            Problem::DisplayName => Some(Field::DisplayName),
            Problem::PlayerId | Problem::PlayerIdTaken => Some(Field::PlayerId),
            _ => None,
        };
        if let Some(field) = field {
            self.focus = Some(field);
            self.keyboard = None;
        }
        self.notice = Notice::Failure(problem);
    }

    pub(crate) fn is_registration(&self) -> bool {
        self.page.signup()
    }
    pub(crate) fn preview_appearance(&self) -> Option<&'static str> {
        (self.is_registration() || self.page.onboarding()).then(|| LOOKS[self.appearance].0)
    }
    pub(super) fn request(&self, endpoint: &str) -> Result<(Job, Value), Problem> {
        let identity = self.page.signup().then(|| self.identity()).transpose()?;
        let email = self.field(Field::Email).trim();
        let pass = self.field(Field::Password);
        if self.page.fields().contains(&Field::Email) && !valid_email(email) {
            return Err(Problem::Email);
        }
        if self.page.fields().contains(&Field::Password)
            && (pass.chars().count() < 12 || pass.len() > 128)
        {
            return Err(Problem::Password);
        }
        if self.page.fields().contains(&Field::Confirm) && pass != self.field(Field::Confirm) {
            return Err(Problem::Confirm);
        }
        let appearance = LOOKS.get(self.appearance).ok_or(Problem::Invalid)?.0;
        let (job, mut payload) = match self.page {
            Page::Register => (
                Job::Register,
                json!({"action":"register","email":email,"password":pass,"appearance":appearance}),
            ),
            Page::Login => (
                Job::Login,
                json!({"action":"login","email":email,"password":pass}),
            ),
            Page::Forgot => (Job::Forgot, json!({"action":"forgot","email":email})),
            Page::Verify | Page::Reset => {
                let (job, which) = if self.page == Page::Verify {
                    (Job::Verify, "verify")
                } else {
                    (Job::Reset, "reset")
                };
                let token =
                    proof(self.field(Field::Proof), which, endpoint).ok_or(Problem::Proof)?;
                (job, json!({"action":which,"password":pass,"token":token}))
            }
            Page::KeyRegister => {
                if !self.backed_up || !account::valid_token(&self.generated) {
                    return Err(Problem::Backup);
                }
                (
                    Job::KeyRegister,
                    json!({"action":"key_register","key":self.generated,"appearance":appearance}),
                )
            }
            Page::KeyLogin => {
                let key = self.field(Field::Key).trim().to_ascii_lowercase();
                if !account::valid_token(&key) {
                    return Err(Problem::Key);
                }
                (Job::Login, json!({"action":"key_login","key":key}))
            }
            _ => return Err(Problem::Invalid),
        };
        if let Some(identity) = identity {
            payload["display_name"] = Value::String(identity.display_name);
            payload["player_id"] = Value::String(identity.player_id);
        }
        Ok((job, payload))
    }
}
pub(super) const LOOKS: [(&str, &str, &str); 3] = [
    ("human_base", "Explorer", "Explorador"),
    ("frontier_soldier", "Soldier", "Soldado"),
    ("relic_scout", "Adventurer", "Aventureira"),
];
pub(super) fn look_index(id: &str) -> Option<usize> {
    LOOKS.iter().position(|row| row.0 == id)
}
fn valid_email(s: &str) -> bool {
    let Some((name, domain)) = s.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && name.len() <= 64
        && s.len() <= 254
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&b))
        && domain.contains('.')
        && domain.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}
fn proof(value: &str, action: &str, endpoint: &str) -> Option<String> {
    let raw = value.trim();
    let code = if raw.contains("://") {
        raw.strip_prefix(&format!("{}/account/#{action}=", origin(endpoint)?))?
    } else {
        raw
    };
    let code = code.to_ascii_lowercase();
    account::valid_token(&code).then_some(code)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_account_editing_preserves_unicode_and_bounds_on_paste() {
        let mut e = Editor::default();
        assert!(e.insert("Fronteira çá!", Field::Password));
        e.step(false, false);
        e.erase(false);
        assert_eq!(e.value, "Fronteira ç!");
        e.all();
        assert!(!e.insert(&"x".repeat(129), Field::Password));
        assert!(e.insert("válida @!#", Field::Password));
        assert_eq!(e.value, "válida @!#");
    }
    #[test]
    fn native_account_requires_a_saved_key_and_the_selected_character() {
        let mut f = Form::new(false);
        f.open(Page::KeyRegister);
        f.load_identity(Some(PlayerIdentity::new("Iara", "iara").unwrap()));
        f.appearance = 2;
        assert!(matches!(f.request("wss://site/ws"), Err(Problem::Backup)));
        f.backed_up = true;
        assert_eq!(
            f.request("wss://site/ws").unwrap().1["appearance"],
            "relic_scout"
        );
    }
    #[test]
    fn native_account_preserves_a_custom_player_id_on_both_signup_paths() {
        let mut f = Form::new(false);
        f.open(Page::Register);
        f.editors[Field::DisplayName as usize] = Editor::with_value("João da Mata".into());
        f.field_edited(Field::DisplayName);
        assert_eq!(f.field(Field::PlayerId), "joao-da-mata");
        f.editors[Field::PlayerId as usize] = Editor::with_value("Guia_42".into());
        f.field_edited(Field::PlayerId);
        f.editors[Field::DisplayName as usize] = Editor::with_value("João da Serra".into());
        f.field_edited(Field::DisplayName);
        assert_eq!(f.field(Field::PlayerId), "Guia_42");

        f.editors[Field::Email as usize] = Editor::with_value("joao@example.invalid".into());
        let password = Editor::with_value("password-test-42".into());
        f.editors[Field::Password as usize] = password.clone();
        f.editors[Field::Confirm as usize] = password;
        let (_, email) = f.request("wss://world.test/ws").unwrap();
        f.open(Page::KeyRegister);
        f.backed_up = true;
        let (_, key) = f.request("wss://world.test/ws").unwrap();
        for payload in [email, key] {
            assert_eq!(payload["display_name"], "João da Serra");
            assert_eq!(payload["player_id"], "guia_42");
        }
        f.show_problem(Problem::PlayerIdTaken);
        assert!(matches!(f.focus, Some(Field::PlayerId)));
        assert_eq!(f.field(Field::PlayerId), "Guia_42");
    }
    #[test]
    fn native_account_recovery_accepts_only_the_matching_proof_and_origin() {
        let code = "a".repeat(64);
        let link = format!("https://world.test/account/#reset={code}");
        assert_eq!(proof(&link, "reset", "wss://world.test/ws"), Some(code));
        assert!(proof(&link, "verify", "wss://world.test/ws").is_none());
        assert!(proof(&link, "reset", "wss://elsewhere.test/ws").is_none());
        assert!(valid_email("ana+beta@example.invalid"));
        assert!(!valid_email("ana..x@example.invalid"));
    }
}
