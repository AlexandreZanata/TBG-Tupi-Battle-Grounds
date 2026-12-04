//! Launch native clients or accept an explicit browser startup handoff.

#[cfg(not(target_arch = "wasm32"))]
mod desktop;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    desktop::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

#[cfg(target_arch = "wasm32")]
fn claim_window() -> Result<(), JsValue> {
    use std::cell::Cell;

    thread_local! {
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }
    if STARTED.with(|started| started.replace(true)) {
        return Err(JsValue::from_str("The Origins client is already running"));
    }
    Ok(())
}

/// The desktop browser host calls this once with a transient local credential.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start_game(endpoint: String, credential_hex: String) -> Result<(), JsValue> {
    use tbg_world_client::game;

    let credential = game::parse_credential(&credential_hex)
        .ok_or_else(|| JsValue::from_str("Invalid credential format"))?;
    claim_window()?;
    game::run(
        endpoint,
        credential,
        "assets".to_owned(),
        game::GameOptions::default(),
    )
    .map_err(JsValue::from_str)
}

/// Start the same offline practice presentation used by the native executable.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start_raptor_prototype() -> Result<(), JsValue> {
    claim_window()?;
    tbg_world_client::prototype::run("assets".to_owned(), None, (1280, 720), false)
        .map_err(|message| JsValue::from_str(&message))
}

/// Show the shared landscape and live roster model in the host's menu frame.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start_menu_portrait(appearance: &str) -> Result<(), JsValue> {
    claim_window()?;
    tbg_world_client::menu_scene::browser::run(appearance);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn set_menu_appearance(appearance: &str) {
    tbg_world_client::menu_scene::browser::select(appearance);
}
