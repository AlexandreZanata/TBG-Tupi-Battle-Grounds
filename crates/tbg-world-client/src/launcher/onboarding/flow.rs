//! Onboarding step order, its two account requests and how their replies move the launcher.

use super::{Receipt, Status, character, offer::offer};
use crate::{
    game::settings::{self, SettingsState},
    launcher::{
        LauncherOptions, account,
        api::{self, Job, Problem, Reply, Requests},
        form::{Form, LOOKS, Notice, Page},
    },
};
use serde_json::{Value, json};

/// Where Back leads from an onboarding page; the first step returns to the main menu.
pub(in crate::launcher) fn previous(page: Page) -> Page {
    match page {
        Page::OnboardMount => Page::OnboardExplorer,
        Page::OnboardWeapon => Page::OnboardMount,
        Page::OnboardConfirm => Page::OnboardWeapon,
        Page::OnboardReceipt => Page::Session,
        _ => Page::Home,
    }
}

/// Ask whether the signed-in explorer must still choose before entering the world. The
/// account service resolves the character from the session; a known id is only checked.
pub(in crate::launcher) fn check(form: &mut Form, opts: &LauncherOptions, requests: &mut Requests) {
    let character = form
        .onboarding
        .character
        .clone()
        .or_else(|| character::read(&opts.token_file));
    let Some(token) = account::read(&opts.token_file) else {
        form.play_after = true;
        form.open(if form.mail == Some(false) {
            Page::KeyLogin
        } else {
            Page::Login
        });
        form.notice = Notice::Reauth;
        return;
    };
    let body = match &character {
        Some(character) => json!({"action":"onboarding","session":token,"character":character}),
        None => json!({"action":"onboarding","session":token}),
    };
    requests.submit(&opts.endpoint, Job::Onboarding, body);
    form.onboarding.character = character;
}

/// The primary action of an onboarding page (its button, Enter or Space).
pub(in crate::launcher) fn advance(
    form: &mut Form,
    opts: &LauncherOptions,
    requests: &mut Requests,
) {
    let offer = offer();
    match form.page {
        Page::OnboardExplorer => form.open(Page::OnboardMount),
        Page::OnboardMount if form.onboarding.mount < offer.mounts.len() => {
            form.open(Page::OnboardWeapon)
        }
        Page::OnboardWeapon if form.onboarding.weapon < offer.weapons.len() => {
            form.open(Page::OnboardConfirm)
        }
        Page::OnboardConfirm => match confirmation(form, opts) {
            // A retry after a lost reply is safe: the server returns the same receipt.
            Ok(body) => requests.submit(&opts.endpoint, Job::Onboard, body),
            Err(problem) => fail(form, problem),
        },
        Page::OnboardReceipt => {
            form.open(Page::Session);
            form.notice = Notice::Saved;
        }
        _ => fail(form, Problem::Invalid),
    }
}
fn fail(form: &mut Form, problem: Problem) {
    form.notice = Notice::Failure(problem);
    form.changed();
}

fn confirmation(form: &Form, opts: &LauncherOptions) -> Result<Value, Problem> {
    let offer = offer();
    let token = account::read(&opts.token_file).ok_or(Problem::Storage)?;
    let appearance = LOOKS.get(form.appearance).ok_or(Problem::Invalid)?.0;
    let mount = offer
        .mounts
        .get(form.onboarding.mount)
        .ok_or(Problem::Invalid)?;
    let weapon = offer
        .weapons
        .get(form.onboarding.weapon)
        .ok_or(Problem::Invalid)?;
    let mut body = json!({
        "action":"onboard","session":token,
        "appearance":appearance,"mount":mount.key,"weapon":weapon.key
    });
    if let Some(character) = form.onboarding.character.as_deref() {
        body["character"] = Value::from(character);
    }
    Ok(body)
}

/// Apply an onboarding reply. Returns true when the explorer may enter the world now.
pub(in crate::launcher) fn reply(
    job: Job,
    result: api::Result,
    form: &mut Form,
    settings: &mut SettingsState,
) -> bool {
    match (job, result) {
        (Job::Onboarding, Ok(Reply::Onboarding(Status::Required))) => {
            form.play_after = false;
            form.onboarding.restart();
            form.open(Page::OnboardExplorer);
        }
        (Job::Onboarding, Ok(Reply::Onboarding(Status::Completed(_)))) => {
            if form.play_after {
                form.play_after = false;
                return true;
            }
            form.open(Page::Session);
            form.notice = Notice::Saved;
        }
        (Job::Onboard, Ok(Reply::Onboarding(Status::Completed(Some(receipt))))) => {
            received(form, settings, receipt)
        }
        (_, Err(Problem::Denied)) => form.notice = Notice::Refused,
        (_, Err(problem)) => form.notice = Notice::Failure(problem),
        _ => form.notice = Notice::Failure(Problem::Offline),
    }
    false
}
fn received(form: &mut Form, settings: &mut SettingsState, receipt: Receipt) {
    // The server's stored human wins over the local selection.
    if let Some(index) = receipt.appearance
        && let Some(look) = LOOKS.get(index)
    {
        form.appearance = index;
        settings.appearance = look.0.to_owned();
        settings::storage::save(settings);
    }
    form.onboarding.receipt = Some(receipt);
    form.open(Page::OnboardReceipt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_confirmation_sends_the_selected_starters_and_any_known_character() {
        let dir = std::env::temp_dir().join(format!("tbg-onboarding-flow-{}", std::process::id()));
        let opts = LauncherOptions {
            endpoint: "invalid".into(),
            token_file: dir.join("credential.token"),
            asset_root: "unused".into(),
        };
        account::save(&opts.token_file, &"c".repeat(64)).unwrap();
        let mut form = Form::new(true);
        form.appearance = 1;
        // A saved session without a known character still confirms: the server resolves it.
        let unnamed = confirmation(&form, &opts).unwrap();
        assert!(unnamed.get("character").is_none());
        form.onboarding.character = Some("7".into());
        let body = confirmation(&form, &opts).unwrap();
        assert_eq!(body["appearance"], "frontier_soldier");
        assert_eq!(body["character"], "7");
        assert_eq!(body["mount"], "starter-mount");
        assert_eq!(body["weapon"], "arco-explorador");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
