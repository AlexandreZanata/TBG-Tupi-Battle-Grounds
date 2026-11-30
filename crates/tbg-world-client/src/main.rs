//! Launch native clients or accept an explicit browser startup handoff.

#[cfg(not(target_arch = "wasm32"))]
mod desktop;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    desktop::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}

/// The desktop browser host calls this once with a transient local credential.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start_game(endpoint: String, credential_hex: String) -> Result<(), wasm_bindgen::JsValue> {
    use std::cell::Cell;
    use tbg_world_client::game;
    use wasm_bindgen::JsValue;

    thread_local! {
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }

    let credential = game::parse_credential(&credential_hex)
        .ok_or_else(|| JsValue::from_str("Invalid credential format"))?;
    if STARTED.with(|started| started.replace(true)) {
        return Err(JsValue::from_str("The Origins client is already running"));
    }
    game::run(endpoint, credential, "assets".to_owned()).map_err(JsValue::from_str)
}
