//! Native account actions, keyboard/IME and clipboard edits, and asynchronous response handling.

use super::{
    Choice, LauncherOptions, account,
    api::{Job, Problem, Reply, Requests},
    form::{Form, LOOKS, Notice, Page, SystemError},
    onboarding::{self, character},
};
use crate::game::{
    i18n::{LanguagePreference, Locale},
    settings::{self, SettingsState},
};
use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    ui::RelativeCursorPosition,
    window::{FileDragAndDrop, Ime, PrimaryWindow},
};
use serde_json::json;
use std::fs;

#[derive(Default)]
pub(super) struct ClipboardState(Option<arboard::Clipboard>);
impl ClipboardState {
    fn get(&mut self) -> Result<&mut arboard::Clipboard, Problem> {
        if self.0.is_none() {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut().ok_or(Problem::Invalid)
    }
    fn paste(&mut self, form: &mut Form) {
        let Ok(text) = self
            .get()
            .and_then(|c| c.get_text().map_err(|_| Problem::Invalid))
        else {
            form.notice = Notice::Failure(Problem::Invalid);
            form.changed();
            return;
        };
        if let Some((editor, field)) = form.input() {
            let text = if matches!(
                field,
                super::Field::Proof | super::Field::Email | super::Field::Key
            ) {
                text.trim()
            } else {
                &text
            };
            if editor.insert(text, field) {
                form.field_edited(field);
            } else {
                form.notice = Notice::Failure(Problem::Invalid);
                form.changed();
            }
        }
    }
}

fn open_account(form: &mut Form, opts: &LauncherOptions, requests: &mut Requests) {
    form.open(if form.signed_in {
        Page::Session
    } else {
        Page::Login
    });
    if form.mail.is_none() {
        requests.submit(&opts.endpoint, Job::Options, serde_json::Value::Null);
    }
}
/// Shared navigation for a clicked control and its keyboard shortcut.
fn navigate(form: &mut Form, choice: Choice) -> bool {
    match choice {
        Choice::Go(page) => {
            if form.page != page {
                form.open(page);
            }
        }
        Choice::Signup => form.open(if form.mail == Some(false) {
            Page::KeyRegister
        } else {
            Page::Register
        }),
        Choice::Renew => {
            form.play_after = false;
            form.open(if form.mail == Some(false) {
                Page::KeyLogin
            } else {
                Page::Login
            });
        }
        Choice::Look(i) if i < LOOKS.len() => {
            form.appearance = i;
            form.changed();
        }
        // Out-of-range indices cannot be confirmed: the onboarding step checks them.
        Choice::Mount(i) => {
            form.onboarding.mount = i;
            form.changed();
        }
        Choice::Weapon(i) => {
            form.onboarding.weapon = i;
            form.changed();
        }
        Choice::Creator(action) => onboarding::creator::act(form, action),
        Choice::Focus(f) => {
            form.focus = Some(f);
            form.changed();
        }
        Choice::Backup => {
            form.backed_up = !form.backed_up;
            form.changed();
        }
        Choice::Reveal => {
            form.reveal = !form.reveal;
            form.changed();
        }
        Choice::Back => {
            let page = match form.page {
                Page::Home => return false,
                page if page.onboarding() => match onboarding::flow::back(form) {
                    Some(page) => page,
                    // The creator stepped back a tab and stays open.
                    None => return true,
                },
                Page::PublicIdentity => Page::Session,
                Page::Settings | Page::Session | Page::Login | Page::KeyLogin => Page::Home,
                _ if form.mail == Some(false) => Page::KeyLogin,
                _ => Page::Login,
            };
            if page == Page::Home {
                form.play_after = false;
            }
            form.open(page);
        }
        _ => return false,
    }
    true
}
fn online(form: &mut Form, opts: &LauncherOptions, requests: &mut Requests) {
    if let Some(token) = account::read(&opts.token_file) {
        requests.submit(
            &opts.endpoint,
            Job::Check,
            json!({"action":"check_session","session":token}),
        );
    } else {
        form.signed_in = false;
        form.play_after = true;
        open_account(form, opts, requests);
        form.notice = Notice::Enter;
        form.changed();
    }
}
fn enter(form: &mut Form, opts: &LauncherOptions, exit: &mut MessageWriter<AppExit>) {
    match super::launch(opts) {
        Ok(()) => {
            exit.write(AppExit::Success);
        }
        Err(error) => {
            bevy::log::error!("the game could not be started: {error}");
            form.notice = Notice::System(Problem::Launch, SystemError::from(&error));
            form.changed();
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Typing<'w, 's> {
    key: MessageReader<'w, 's, KeyboardInput>,
    ime: MessageReader<'w, 's, Ime>,
    clipboard: NonSendMut<'w, ClipboardState>,
}
impl Typing<'_, '_> {
    fn edit(&mut self, form: &mut Form, keys: &ButtonInput<KeyCode>, enabled: bool) {
        let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        for event in self.key.read() {
            if !enabled || event.state != ButtonState::Pressed || form.focus.is_none() {
                continue;
            }
            // AltGr often arrives as Ctrl+RightAlt on international Windows layouts.
            if ctrl && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) {
                match event.key_code {
                    KeyCode::KeyA => {
                        if let Some((editor, _)) = form.input() {
                            editor.all();
                        }
                    }
                    KeyCode::KeyV if !event.repeat => self.clipboard.paste(form),
                    _ => {}
                }
                continue;
            }
            let Some((editor, field)) = form.input() else {
                continue;
            };
            let changed = match event.key_code {
                KeyCode::Backspace => editor.erase(false),
                KeyCode::Delete => editor.erase(true),
                KeyCode::ArrowLeft => {
                    editor.step(false, shift);
                    false
                }
                KeyCode::ArrowRight => {
                    editor.step(true, shift);
                    false
                }
                KeyCode::Home => {
                    editor.move_to(0, shift);
                    false
                }
                KeyCode::End => {
                    editor.move_to(editor.value.len(), shift);
                    false
                }
                _ => event
                    .text
                    .as_deref()
                    .is_some_and(|text| editor.insert(text, field)),
            };
            if changed {
                form.field_edited(field);
            }
        }
        for event in self.ime.read() {
            if enabled
                && let Ime::Commit { value, .. } = event
                && let Some((editor, f)) = form.input()
                && editor.insert(value, f)
            {
                form.field_edited(f);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut win: Single<&mut Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&Choice, &RelativeCursorPosition, &UiGlobalTransform)>,
    mut update: MessageWriter<crate::desktop_update::LauncherActivation>,
    mut audio: MessageWriter<crate::game::launcher_audio::Activate>,
    mut typing: Typing,
    mut form: ResMut<Form>,
    opts: Res<LauncherOptions>,
    mut settings: ResMut<SettingsState>,
    mut requests: ResMut<Requests>,
    mut exit: MessageWriter<AppExit>,
    gate: Res<crate::desktop_update::Gate>,
) {
    // The update notice covers the menu: nothing behind it takes a click or a key.
    let enabled = win.focused && !requests.busy() && !gate.is_open();
    let ime = enabled && form.focus.is_some();
    if win.ime_enabled != ime {
        win.ime_enabled = ime;
    }
    typing.edit(&mut form, &keys, enabled);
    if !enabled {
        return;
    }
    if keys.any_just_pressed([KeyCode::Tab, KeyCode::ArrowDown, KeyCode::ArrowUp]) {
        let reverse = keys.just_pressed(KeyCode::ArrowUp)
            || (keys.just_pressed(KeyCode::Tab)
                && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
        let mut ordered: Vec<_> = buttons
            .iter()
            .map(|(b, _, pos)| (*b, pos.translation))
            .collect();
        ordered.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
        if !ordered.is_empty() {
            let current = form.keyboard.or(form.focus.map(Choice::Focus));
            let next = match ordered.iter().position(|v| Some(v.0) == current) {
                Some(i) if reverse => (i + ordered.len() - 1) % ordered.len(),
                Some(i) => (i + 1) % ordered.len(),
                None if reverse => ordered.len() - 1,
                None => 0,
            };
            let choice = ordered[next].0;
            form.keyboard = Some(choice);
            let field = if let Choice::Focus(f) = choice {
                Some(f)
            } else {
                None
            };
            if form.focus != field {
                form.focus = field;
                form.changed();
            }
        }
        return;
    }
    let click = mouse
        .just_pressed(MouseButton::Left)
        .then(|| {
            buttons
                .iter()
                .find(|(_, c, _)| c.cursor_over())
                .map(|(b, _, _)| *b)
        })
        .flatten();
    let action = click.or_else(|| shortcut(&form, &keys));
    let Some(choice) = action else { return };
    if click.is_some() {
        form.keyboard = None;
    }
    if !matches!(choice, Choice::Focus(_)) {
        audio.write(crate::game::launcher_audio::Activate(matches!(
            choice,
            Choice::Back | Choice::Quit
        )));
    }
    if navigate(&mut form, choice) {
        return;
    }
    match choice {
        Choice::Account => open_account(&mut form, &opts, &mut requests),
        Choice::EditIdentity => request_identity(&mut form, &opts, &mut requests, Job::GetIdentity),
        Choice::SuggestPlayerId => {
            form.use_suggested_player_id();
            form.notice = Notice::None;
            form.changed();
        }
        Choice::Play => online(&mut form, &opts, &mut requests),
        Choice::Updates => {
            if tbg_origins_updater::Installation::detect().is_ok() {
                update.write(crate::desktop_update::LauncherActivation);
            } else if !account::open_url(
                "https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/latest",
            ) {
                form.notice = Notice::Failure(Problem::Offline);
                form.changed();
            }
        }
        Choice::Mute | Choice::Quieter | Choice::Louder => {
            match choice {
                Choice::Mute => settings.muted = !settings.muted,
                Choice::Quieter => settings.master_volume = (settings.master_volume - 0.1).max(0.),
                _ => settings.master_volume = (settings.master_volume + 0.1).min(1.),
            }
            settings::storage::save(&settings);
            form.changed();
        }
        Choice::Quit => {
            exit.write(AppExit::Success);
        }
        Choice::Web => {
            form.notice = if account::open(&opts.endpoint) {
                Notice::Web
            } else {
                Notice::Failure(Problem::Offline)
            };
            form.changed();
        }
        Choice::Language => {
            settings.language = if settings.active_locale() == Locale::PtBr {
                LanguagePreference::EnUs
            } else {
                LanguagePreference::PtBr
            };
            settings::storage::save(&settings);
            form.changed();
        }
        Choice::Copy => {
            form.notice = if typing
                .clipboard
                .get()
                .and_then(|c| {
                    c.set_text(form.generated.clone())
                        .map_err(|_| Problem::Invalid)
                })
                .is_ok()
            {
                Notice::Copied
            } else {
                Notice::Failure(Problem::Invalid)
            };
            form.changed();
        }
        Choice::Paste => typing.clipboard.paste(&mut form),
        Choice::Logout => {
            if let Some(token) = account::read(&opts.token_file) {
                requests.submit(
                    &opts.endpoint,
                    Job::Logout,
                    json!({"action":"logout","session":token}),
                );
            } else {
                form.signed_in = false;
                form.onboarding.character = None;
                character::forget(&opts.token_file);
                forget_identity(&mut form, &opts.token_file);
                form.open(Page::Home);
            }
        }
        Choice::Submit if form.page.onboarding() => {
            onboarding::flow::advance(&mut form, &opts, &mut requests)
        }
        Choice::Submit if form.page == Page::PublicIdentity => {
            request_identity(&mut form, &opts, &mut requests, Job::SetIdentity)
        }
        Choice::Submit => match form.request(&opts.endpoint) {
            Ok((job, body)) => requests.submit(&opts.endpoint, job, body),
            Err(e) => {
                form.show_problem(e);
                form.changed();
            }
        },
        _ => {}
    }
}

fn request_identity(form: &mut Form, opts: &LauncherOptions, requests: &mut Requests, job: Job) {
    let Some(token) = account::read(&opts.token_file) else {
        signed_out(form, opts, job);
        form.play_after = false;
        form.changed();
        return;
    };
    let mut body = if job == Job::SetIdentity {
        let identity = match form.identity() {
            Ok(identity) => identity,
            Err(problem) => {
                form.show_problem(problem);
                form.changed();
                return;
            }
        };
        json!({
            "action":"set_identity", "session":token,
            "display_name":identity.display_name, "player_id":identity.player_id
        })
    } else {
        form.open(Page::PublicIdentity);
        json!({"action":"get_identity", "session":token})
    };
    if let Some(character) = form
        .onboarding
        .character
        .clone()
        .or_else(|| character::read(&opts.token_file))
    {
        body["character"] = serde_json::Value::String(character);
    }
    requests.submit(&opts.endpoint, job, body);
}

fn shortcut(form: &Form, keys: &ButtonInput<KeyCode>) -> Option<Choice> {
    if keys.just_pressed(KeyCode::Escape) {
        return Some(if form.page == Page::Home {
            Choice::Quit
        } else {
            Choice::Back
        });
    }
    if form.page == Page::Home && keys.just_pressed(KeyCode::KeyA) {
        return Some(Choice::Account);
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        || (form.focus.is_none() && keys.just_pressed(KeyCode::Space))
    {
        // A focused slider track has no action of its own: Enter keeps the page's primary one.
        if let Some(choice) = form.keyboard
            && !matches!(
                choice,
                Choice::Focus(_) | Choice::Creator(onboarding::creator::Action::Track(_))
            )
        {
            return Some(choice);
        }
        if form.page == Page::Settings {
            return Some(Choice::Back);
        }
        return Some(if matches!(form.page, Page::Home | Page::Session) {
            Choice::Play
        } else {
            Choice::Submit
        });
    }
    None
}

pub(super) fn poll(
    mut requests: ResMut<Requests>,
    mut form: ResMut<Form>,
    opts: Res<LauncherOptions>,
    mut settings: ResMut<SettingsState>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some((job, result)) = requests.poll() else {
        return;
    };
    match (job, result) {
        (_, Ok(Reply::Session(token, appearance, id))) => {
            form.awaiting_confirmation = false;
            if let Err(error) = account::save(&opts.token_file, &token) {
                form.notice = Notice::System(Problem::Storage, SystemError::from(&error));
            } else {
                signed_in(&mut form, &opts, &mut settings, appearance, id);
                // ADR-0035: the world opens only after onboarding; servers that do not name
                // the character predate it.
                if form.onboarding.character.is_some() {
                    onboarding::flow::check(&mut form, &opts, &mut requests);
                } else if form.play_after {
                    form.play_after = false;
                    enter(&mut form, &opts, &mut exit);
                }
            }
        }
        (Job::Options, Ok(Reply::Options(mail))) => {
            form.mail = Some(mail);
            if !mail && form.page == Page::Login {
                form.open(Page::KeyLogin);
            }
        }
        (Job::Check, Ok(Reply::Done)) => {
            form.play_after = true;
            onboarding::flow::check(&mut form, &opts, &mut requests);
        }
        (Job::Logout, Ok(Reply::Done) | Err(Problem::Denied))
        | (Job::Check | Job::Onboarding, Err(Problem::Denied)) => signed_out(&mut form, &opts, job),
        (Job::Onboarding | Job::Onboard | Job::Identity, result) => {
            if onboarding::flow::reply(job, result, &mut form, &mut settings, &opts.token_file) {
                enter(&mut form, &opts, &mut exit);
            }
        }
        (Job::GetIdentity, Ok(Reply::PublicIdentity(identity))) => form.load_identity(identity),
        (Job::SetIdentity, Ok(Reply::PublicIdentity(Some(identity)))) => {
            form.load_identity(Some(identity));
            form.notice = Notice::IdentitySaved;
        }
        (Job::GetIdentity | Job::SetIdentity, Err(Problem::Denied)) => {
            signed_out(&mut form, &opts, job);
            form.play_after = false;
        }
        // The emailed link confirms the account by itself: the explorer returns to sign-in with
        // the email and password just typed, and only has to press Sign in after opening it.
        (Job::Register, Ok(Reply::Done)) => {
            let password = form.editors[super::Field::Password as usize].clone();
            form.open(Page::Login);
            form.editors[super::Field::Password as usize] = password;
            form.focus = None;
            form.awaiting_confirmation = true;
            form.notice = Notice::ConfirmEmail;
        }
        (Job::Forgot, Ok(Reply::Done)) => {
            form.open(Page::Reset);
            form.notice = Notice::MailSent;
        }
        (Job::Login, Err(Problem::Denied)) if form.awaiting_confirmation => {
            form.notice = Notice::ConfirmFirst;
        }
        (Job::Reset | Job::Verify, Ok(Reply::Done)) => {
            form.open(Page::Login);
            form.notice = if job == Job::Verify {
                Notice::Verified
            } else {
                Notice::Reset
            };
        }
        (_, Err(e)) => form.show_problem(e),
        _ => form.notice = Notice::Failure(Problem::Invalid),
    }
    form.changed();
}
/// Record a fresh sign-in: the character used for onboarding checks and the server's appearance.
fn signed_in(
    form: &mut Form,
    opts: &LauncherOptions,
    settings: &mut SettingsState,
    appearance: Option<usize>,
    id: Option<String>,
) {
    form.signed_in = true;
    match &id {
        // Losing the id only costs one more sign-in later, so a failed write is not fatal.
        Some(id) => {
            let _ = character::save(&opts.token_file, id);
        }
        None => character::forget(&opts.token_file),
    }
    // The signed-in account may differ; the onboarding check that follows reports its look.
    forget_identity(form, &opts.token_file);
    form.onboarding.character = id;
    if let Some(i) = appearance
        && let Some(look) = LOOKS.get(i)
    {
        form.appearance = i;
        settings.appearance = look.0.to_owned();
        settings::storage::save(settings);
    }
    form.open(Page::Session);
    form.notice = Notice::Saved;
}
/// Drop the ADR-0047 look of an account that no longer owns this session.
fn forget_identity(form: &mut Form, token_file: &std::path::Path) {
    // A leftover copy is harmless: it is read only with a session and replaced by its reply.
    let _ = onboarding::creator::stored::forget(token_file);
    form.onboarding.identity = None;
}
/// The session ended (sign-out) or was refused (expired, revoked or not this character's).
fn signed_out(form: &mut Form, opts: &LauncherOptions, job: Job) {
    account::make_writable(&opts.token_file);
    match fs::remove_file(&opts.token_file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            bevy::log::error!(
                "session file {} could not be removed: {e}",
                opts.token_file.display()
            );
            form.notice = Notice::System(Problem::Storage, SystemError::from(&e));
            return;
        }
    }
    character::forget(&opts.token_file);
    forget_identity(form, &opts.token_file);
    form.onboarding.character = None;
    form.signed_in = false;
    let expired = job != Job::Logout;
    form.play_after = expired;
    if expired {
        form.open(Page::Login);
        form.notice = Notice::Expired;
    } else {
        form.open(Page::Home);
        form.notice = Notice::Out;
    }
}
pub(super) fn dropped(
    mut drops: MessageReader<FileDragAndDrop>,
    opts: Res<LauncherOptions>,
    requests: Res<Requests>,
    mut form: ResMut<Form>,
) {
    for event in drops.read() {
        if requests.busy() {
            continue;
        }
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = event {
            if account::import(path_buf, &opts.token_file).is_ok() {
                // The imported session may belong to another account.
                character::forget(&opts.token_file);
                forget_identity(&mut form, &opts.token_file);
                form.onboarding.character = None;
                form.signed_in = true;
                form.open(Page::Session);
                form.notice = Notice::Imported;
            } else {
                form.notice = Notice::BadImport;
            }
            form.changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_account_button_and_signup_stay_on_native_pages_without_a_browser() {
        let opts = LauncherOptions {
            endpoint: "invalid".into(),
            token_file: "unused".into(),
            asset_root: "unused".into(),
        };
        let mut form = Form::new(false);
        form.mail = Some(true);
        let mut requests = Requests::default();
        open_account(&mut form, &opts, &mut requests);
        assert!(form.page == Page::Login && !requests.busy());
        assert!(navigate(&mut form, Choice::Signup) && form.page == Page::Register);
        assert!(
            navigate(&mut form, Choice::Go(Page::KeyRegister)) && form.page == Page::KeyRegister
        );
        assert_eq!(form.generated.len(), 64);
    }
}
