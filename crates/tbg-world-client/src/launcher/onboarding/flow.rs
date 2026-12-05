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
        api::{self, Identity, Job, Problem, Reply, Requests},
        form::{Form, LOOKS, Notice, Page},
    },
};
use serde_json::{Value, json};
use std::path::Path;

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
/// creator's first tab and from every other page it leads to [`previous`]. The one-time
/// customization was opened from the account page and returns there.
pub(in crate::launcher) fn back(form: &mut Form) -> Option<Page> {
    let creator = &mut form.onboarding.creator;
    if form.page != Page::OnboardExplorer {
        return Some(previous(form.page));
    }
    if let Some(tab) = creator.tab.previous() {
        creator.tab = tab;
        form.changed();
        return None;
    }
    Some(match creator.mode {
        CreatorMode::Onboarding => previous(form.page),
        CreatorMode::LegacyOnce => Page::Session,
    })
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
        Page::OnboardExplorer => explorer(form, opts, requests),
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

/// The creator's primary button walks its tabs. Its last tab leads a new explorer on to the
/// starter dinosaur and records an existing explorer's one-time look.
fn explorer(form: &mut Form, opts: &LauncherOptions, requests: &mut Requests) {
    let creator = &mut form.onboarding.creator;
    if let Some(tab) = creator.tab.next() {
        creator.tab = tab;
        form.changed();
        return;
    }
    match creator.mode {
        CreatorMode::Onboarding => form.open(Page::OnboardMount),
        // A retry after a lost reply is safe: the server returns the look it stored.
        CreatorMode::LegacyOnce => match customization(form, opts) {
            Ok(body) => requests.submit(&opts.endpoint, Job::Identity, body),
            Err(problem) => fail(form, problem),
        },
    }
}

/// ADR-0047 `identity` request: an onboarded explorer's one first customization.
fn customization(form: &Form, opts: &LauncherOptions) -> Result<Value, Problem> {
    let token = account::read(&opts.token_file).ok_or(Problem::Storage)?;
    let identity = creator::identity(&form.onboarding.creator).ok_or(Problem::Invalid)?;
    let mut body = json!({"action":"identity","session":token,"identity":identity});
    let known = form.onboarding.character.clone();
    if let Some(character) = known.or_else(|| character::read(&opts.token_file)) {
        body["character"] = Value::from(character);
    }
    Ok(body)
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

/// Apply an onboarding or identity reply. Returns true when the explorer may enter the world now.
pub(in crate::launcher) fn reply(
    job: Job,
    result: api::Result,
    form: &mut Form,
    settings: &mut SettingsState,
    token_file: &Path,
) -> bool {
    if let Ok(Reply::Onboarding(_, Some(identity)) | Reply::Identity(_, identity)) = &result {
        remember(form, token_file, *identity);
    }
    match (job, result) {
        (Job::Onboarding, Ok(Reply::Onboarding(Status::Required, _))) => {
            form.play_after = false;
            let look = LOOKS.get(form.appearance).unwrap_or(&LOOKS[0]).0;
            form.onboarding.restart(look);
            form.open(Page::OnboardExplorer);
        }
        (Job::Onboarding, Ok(Reply::Onboarding(Status::Completed(_), _))) => {
            if form.play_after {
                form.play_after = false;
                return true;
            }
            form.open(Page::Session);
            form.notice = Notice::Saved;
        }
        (Job::Onboard, Ok(Reply::Onboarding(Status::Completed(Some(receipt)), _))) => {
            received(form, settings, receipt)
        }
        // The look is recorded; the account page no longer offers the customization. The
        // action is refused while onboarding is required, so any other state is malformed.
        (Job::Identity, Ok(Reply::Identity(Status::Completed(_), _))) => {
            form.open(Page::Session);
            form.notice = Notice::Saved;
        }
        (_, Err(Problem::Denied)) => form.notice = Notice::Refused,
        (_, Err(problem)) => form.notice = Notice::Failure(problem),
        _ => form.notice = Notice::Failure(Problem::Offline),
    }
    false
}
/// Keeps the account's identity state for the account page and the main-menu portrait.
fn remember(form: &mut Form, token_file: &Path, identity: Identity) {
    creator::stored::remember(token_file, &identity);
    form.onboarding.identity = Some(identity);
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
        // ADR-0047: the recipe travels as 96 lowercase hex digits and decodes to the draft.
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
        let opts = LauncherOptions {
            endpoint: "invalid".into(),
            token_file: "unused".into(),
            asset_root: "unused".into(),
        };
        let mut requests = Requests::default();
        let mut form = Form::new(true);
        form.onboarding.restart("human_base");
        form.open(Page::OnboardExplorer);
        for _ in 1..creator::Tab::ALL.len() {
            explorer(&mut form, &opts, &mut requests);
            assert!(form.page == Page::OnboardExplorer);
        }
        assert_eq!(form.onboarding.creator.tab, creator::Tab::Confirm);
        explorer(&mut form, &opts, &mut requests);
        assert!(form.page == Page::OnboardMount && !requests.busy());
        assert!(back(&mut form) == Some(Page::OnboardExplorer));
        form.open(Page::OnboardExplorer);
        // Back steps through the tabs, then leaves the creator for the main menu.
        let steps = std::iter::from_fn(|| back(&mut form).is_none().then_some(())).count();
        assert_eq!(steps, creator::Tab::ALL.len() - 1);
        assert_eq!(form.onboarding.creator.tab, creator::Tab::Body);
        assert!(back(&mut form) == Some(Page::Home));
    }

    #[test]
    fn adr0047_legacy_explorer_records_its_look_once_and_returns_to_the_account() {
        let dir =
            std::env::temp_dir().join(format!("tbg-onboarding-identity-{}", std::process::id()));
        let opts = LauncherOptions {
            endpoint: "invalid".into(),
            token_file: dir.join("credential.token"),
            asset_root: "unused".into(),
        };
        account::save(&opts.token_file, &"d".repeat(64)).unwrap();
        let mut form = Form::new(true);
        form.onboarding.character = Some("9".into());
        form.onboarding.creator =
            creator::Creator::from_legacy_look(CreatorMode::LegacyOnce, "frontier_soldier");
        let body = customization(&form, &opts).unwrap();
        assert_eq!(body["action"], "identity");
        assert_eq!(body["character"], "9");
        let hex = body["identity"].as_str().unwrap();
        assert_eq!(
            Some(hex.to_owned()),
            creator::identity(&form.onboarding.creator)
        );
        assert!(body.get("appearance").is_none() && body.get("mount").is_none());
        // Back from the first tab returns to the account page that offered it.
        form.open(Page::OnboardExplorer);
        assert!(back(&mut form) == Some(Page::Session));

        let mut settings = SettingsState::default();
        let recorded = Identity {
            setup: api::IdentitySetup::Done,
            stored: Some((1, *form.onboarding.creator.recipe())),
        };
        let reply = Ok(Reply::Identity(Status::Completed(None), recorded));
        assert!(!super::reply(
            Job::Identity,
            reply,
            &mut form,
            &mut settings,
            &opts.token_file
        ));
        assert!(form.page == Page::Session && form.notice == Notice::Saved);
        assert_eq!(form.onboarding.identity, Some(recorded));
        assert_eq!(creator::stored::read(&opts.token_file), Some(recorded));
        let refused = Err(Problem::Denied);
        super::reply(
            Job::Identity,
            refused,
            &mut form,
            &mut settings,
            &opts.token_file,
        );
        assert!(form.notice == Notice::Refused);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
