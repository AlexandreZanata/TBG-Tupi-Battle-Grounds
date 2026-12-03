//! Native account actions, keyboard/IME and clipboard edits, and asynchronous response handling.

use super::{
    Choice, LauncherOptions, account,
    api::{Job, Problem, Reply, Requests},
    form::{Form, Notice, Page},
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
            if !editor.insert(text, field) {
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
        Choice::Look(i) if i < super::form::LOOKS.len() => {
            form.appearance = i;
            form.changed();
        }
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
    if super::launch(opts).is_ok() {
        exit.write(AppExit::Success);
    } else {
        form.notice = Notice::Failure(Problem::Storage);
        form.changed();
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
            match event.key_code {
                KeyCode::Backspace => editor.erase(false),
                KeyCode::Delete => editor.erase(true),
                KeyCode::ArrowLeft => editor.step(false, shift),
                KeyCode::ArrowRight => editor.step(true, shift),
                KeyCode::Home => editor.move_to(0, shift),
                KeyCode::End => editor.move_to(editor.value.len(), shift),
                _ => {
                    if let Some(text) = event.text.as_deref()
                        && !text.chars().any(char::is_control)
                    {
                        editor.insert(text, field);
                    }
                }
            }
        }
        for event in self.ime.read() {
            if enabled
                && let Ime::Commit { value, .. } = event
                && let Some((editor, f)) = form.input()
            {
                editor.insert(value, f);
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
) {
    let enabled = win.focused && !requests.busy();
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
                form.open(Page::Home);
            }
        }
        Choice::Submit => match form.request(&opts.endpoint) {
            Ok((job, body)) => requests.submit(&opts.endpoint, job, body),
            Err(e) => {
                form.notice = Notice::Failure(e);
                form.changed();
            }
        },
        _ => {}
    }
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
        if let Some(choice) = form.keyboard
            && !matches!(choice, Choice::Focus(_))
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
        (_, Ok(Reply::Session(token, appearance))) => {
            if account::save(&opts.token_file, &token).is_err() {
                form.notice = Notice::Failure(Problem::Storage);
            } else {
                form.signed_in = true;
                if let Some(i) = appearance {
                    form.appearance = i;
                    settings.appearance = super::form::LOOKS[i].0.to_owned();
                    settings::storage::save(&settings);
                }
                form.open(Page::Session);
                form.notice = Notice::Saved;
                if form.play_after {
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
        (Job::Check, Ok(Reply::Done)) => enter(&mut form, &opts, &mut exit),
        (Job::Logout, Ok(Reply::Done) | Err(Problem::Denied))
        | (Job::Check, Err(Problem::Denied)) => {
            match fs::remove_file(&opts.token_file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    form.notice = Notice::Failure(Problem::Storage);
                    form.changed();
                    return;
                }
            }
            form.signed_in = false;
            form.play_after = job == Job::Check;
            if job == Job::Check {
                form.open(Page::Login);
                form.notice = Notice::Expired;
            } else {
                form.open(Page::Home);
                form.notice = Notice::Out;
            }
        }
        (Job::Register | Job::Forgot, Ok(Reply::Done)) => {
            form.open(if job == Job::Register {
                Page::Verify
            } else {
                Page::Reset
            });
            form.notice = Notice::MailSent;
        }
        (Job::Reset | Job::Verify, Ok(Reply::Done)) => {
            form.open(Page::Login);
            form.notice = if job == Job::Verify {
                Notice::Verified
            } else {
                Notice::Reset
            };
        }
        (_, Err(e)) => form.notice = Notice::Failure(e),
        _ => form.notice = Notice::Failure(Problem::Invalid),
    }
    form.changed();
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
