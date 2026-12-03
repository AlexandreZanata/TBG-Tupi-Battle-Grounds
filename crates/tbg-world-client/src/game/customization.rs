//! Generate durable operation identities for mount customization on desktop and web.

use web_time::{SystemTime, UNIX_EPOCH};

pub(in crate::game) fn mount_operation() -> Option<[u8; 16]> {
    let milliseconds = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis(),
    )
    .ok()?;
    if milliseconds >= 1 << 48 {
        return None;
    }
    let mut bytes = [0; 16];
    fill(&mut bytes)?;
    bytes[..6].copy_from_slice(&milliseconds.to_be_bytes()[2..]);
    bytes[6] = (bytes[6] & 0x0f) | 0x70;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Some(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn fill(bytes: &mut [u8; 16]) -> Option<()> {
    getrandom::fill(bytes).ok()
}

#[cfg(target_arch = "wasm32")]
fn fill(bytes: &mut [u8; 16]) -> Option<()> {
    use wasm_bindgen::JsCast;
    let global = js_sys::global();
    let crypto = js_sys::Reflect::get(&global, &"crypto".into()).ok()?;
    let random = js_sys::Reflect::get(&crypto, &"getRandomValues".into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let data = js_sys::Uint8Array::new_with_length(16);
    random.call1(&crypto, &data).ok()?;
    data.copy_to(bytes);
    Some(())
}
