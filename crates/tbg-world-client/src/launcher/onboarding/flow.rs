//! Onboarding step order, its two account requests and how their replies move the launcher.

use super::{
    Receipt, Status, character,
    creator::{self, CreatorMode},
    offer::offer,
};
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

/// Back inside the creator returns to its previous tab and keeps the page (`None`); from the
/// creator's first tab and from every other page it leads to [`previous`].
pub(in crate::launcher) fn back(form: &mut Form) -> Option<Page> {
    let creator = &mut form.onboarding.creator;
    if form.page == Page::OnboardExplorer
        && let Some(tab) = creator.tab.previous()
    {
        creator.tab = tab;
        form.changed();
        return None;
    }
    Some(previous(form.page))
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
        Page::OnboardExplorer => explorer(form),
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

/// The creator's primary button walks its tabs; its last tab leads on to the starter dinosaur.
fn explorer(form: &mut Form) {
    let creator = &mut form.onboarding.creator;
    if let Some(tab) = creator.tab.next() {
        creator.tab = tab;
        form.changed();
        return;
    }
    match creator.mode {
        CreatorMode::Onboarding => form.open(Page::OnboardMount),
        // ponytail: the one-time customization of an existing explorer needs the account
        // service's `identity` action and its `Job` in api.rs (ADR-0044); until both exist it
        // cannot be confirmed from here.
        CreatorMode::LegacyOnce => fail(form, Problem::Invalid),
    }
}

fn confirmation(form: &Form, opts: &LauncherOptions) -> Result<Value, Problem> {
    let offer = offer();
    let token = account::read(&opts.token_file).ok_or(Problem::Storage)?;
    let mount = offer
        .mounts
        .get(form.onboarding.mount)
        .ok_or(Problem::Invalid)?;
    let weapon = offer
        .weapons
        .get(form.onboarding.weapon)
        .ok_or(Problem::Invalid)?;
    let mut body = json!({
        "action":"onboard","session":token,"mount":mount.key,"weapon":weapon.key
    });
    let identity = creator::onboard_fields(&form.onboarding.creator).ok_or(Problem::Invalid)?;
    for (key, value) in identity {
        body[key] = Value::from(value);
    }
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
            let look = LOOKS.get(form.appearance).unwrap_or(&LOOKS[0]).0;
            form.onboarding.restart(look);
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
    fn onboarding_confirmation_sends_the_identity_starters_and_any_known_character() {
        let dir = std::env::temp_dir().join(format!("tbg-onboarding-flow-{}", std::process::id()));
        let opts = LauncherOptions {
            endpoint: "invalid".into(),
            token_file: dir.join("credential.token"),
            asset_root: "unused".into(),
        };
        account::save(&opts.token_file, &"c".repeat(64)).unwrap();
        let mut form = Form::new(true);
        form.onboarding.restart("frontier_soldier");
        // A saved session without a known character still confirms: the server resolves it.
        let unnamed = confirmation(&form, &opts).unwrap();
        assert!(unnamed.get("character").is_none());
        form.onboarding.character = Some("7".into());
        let body = confirmation(&form, &opts).unwrap();
        assert_eq!(body["appearance"], "frontier_soldier");
        assert_eq!(body["character"], "7");
        assert_eq!(body["mount"], "starter-mount");
        assert_eq!(body["weapon"], "arco-explorador");
        // ADR-0044: the recipe travels as 96 lowercase hex digits and decodes to the draft.
        let identity = body["identity"].as_str().unwrap();
        let limits = crate::appearance::catalog::catalog().limits();
        assert_eq!(
            tbg_world_core::CharacterAppearance::from_hex(identity, &limits).as_ref(),
            Ok(form.onboarding.creator.recipe())
        );
        // A preset without a baked roster human still names a legacy look for older servers.
        form.onboarding.creator.choose_preset(3);
        assert_eq!(
            confirmation(&form, &opts).unwrap()["appearance"],
            "human_base"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn onboarding_creator_walks_its_tabs_before_the_starters_and_back() {
        let mut form = Form::new(true);
        form.onboarding.restart("human_base");
        form.open(Page::OnboardExplorer);
        for _ in 1..creator::Tab::ALL.len() {
            explorer(&mut form);
            assert!(form.page == Page::OnboardExplorer);
        }
        assert_eq!(form.onboarding.creator.tab, creator::Tab::Confirm);
        explorer(&mut form);
        assert!(form.page == Page::OnboardMount);
        assert!(back(&mut form) == Some(Page::OnboardExplorer));
        form.open(Page::OnboardExplorer);
        // Back steps through the tabs, then leaves the creator for the main menu.
        let steps = std::iter::from_fn(|| back(&mut form).is_none().then_some(())).count();
        assert_eq!(steps, creator::Tab::ALL.len() - 1);
        assert_eq!(form.onboarding.creator.tab, creator::Tab::Body);
        assert!(back(&mut form) == Some(Page::Home));
    }
}
