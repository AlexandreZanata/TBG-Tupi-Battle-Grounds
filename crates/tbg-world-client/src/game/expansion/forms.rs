//! Build server-validated clan and vendor commands from the desktop forms.

use serde_json::{Value, json};
use tbg_world_protocol::ExpansionPanel;
use web_time::{SystemTime, UNIX_EPOCH};

use super::{Panel, display::Choice};

pub(super) fn apply(choice: Choice, panel: &mut Panel, clan: &Value, shop: &Value) {
    match choice {
        Choice::Close => {
            panel.open = None;
            if panel.retries == 0 {
                panel.queued = None;
            }
        }
        Choice::Clan => panel.show(ExpansionPanel::Clan),
        Choice::Commerce => panel.show(ExpansionPanel::Commerce),
        Choice::Events => panel.show(ExpansionPanel::Events),
        Choice::Boss => panel.show(ExpansionPanel::Boss),
        Choice::Read(mode) => {
            panel.mode = mode;
            panel.page = 0;
            panel.selected = 0;
            panel.refresh();
        }
        Choice::Next => {
            panel.page = panel.page.saturating_add(1);
            panel.selected = 0;
            panel.refresh();
        }
        Choice::Previous => {
            panel.page = panel.page.saturating_sub(1);
            panel.selected = 0;
            panel.refresh();
        }
        Choice::Select => panel.selected = (panel.selected + 1) % count(clan, panel.mode).max(1),
        Choice::Clear => panel.text.clear(),
        Choice::Retry => {
            panel.queued = panel.unresolved.take();
            panel.retries = 1;
        }
        Choice::Workbench => {
            panel.vendor = if panel.vendor.is_some() {
                None
            } else if shop["vendor"]["id"] == "frontier_trader" {
                Some("capital_workbench")
            } else {
                Some("outpost_market_workbench")
            };
            panel.page = 0;
            panel.refresh();
        }
        Choice::Increase => panel.quantity = panel.quantity.saturating_add(1).min(25),
        Choice::Decrease => panel.quantity = panel.quantity.saturating_sub(1).max(1),
        Choice::Trade if panel.unresolved.is_none() => {
            if let (Some(vendor), Some(entry), Some(revision)) = (
                shop["vendor"]["id"].as_str(),
                shop["entry"]["id"].as_str(),
                shop["entry"]["revision"].as_u64(),
            ) {
                let operation = operation();
                panel.queued = Some((
                    ExpansionPanel::Commerce,
                    json!({
                        "action":"execute", "operation":format!("{operation:032x}"),"vendor":vendor,
                        "entry":entry,"revision":revision,"quantity":panel.quantity,
                    }),
                ));
            }
        }
        Choice::Claim if panel.unresolved.is_none() => {
            if let Some(job) = shop["pending_job"].as_str() {
                panel.queued = Some((
                    ExpansionPanel::Commerce,
                    json!({"action":"claim","job":job}),
                ));
            }
        }
        Choice::Change(kind) if panel.unresolved.is_none() => {
            if let Some((change, revision)) = change(kind, clan, panel) {
                panel.queued = Some((
                    ExpansionPanel::Clan,
                    json!({
                        "action":"change", "change":change, "revision":revision, "clan":clan["clan"]["id"],
                        "operation":(operation() as u64 & i64::MAX as u64).max(1)
                    }),
                ));
                panel.text.clear();
            }
        }
        Choice::Trade | Choice::Claim | Choice::Change(_) => {}
    }
}

pub(super) fn count(clan: &Value, mode: &str) -> usize {
    clan[rows(mode)].as_array().map_or(0, Vec::len)
}

pub(super) fn rows(mode: &str) -> &'static str {
    match mode {
        "search" => "clans",
        "invites" | "requests" | "outgoing" => "tickets",
        "history" => "history",
        _ => "members",
    }
}

fn change(kind: &str, value: &Value, panel: &Panel) -> Option<(Value, u64)> {
    let current_revision = value["clan"]["revision"].as_u64().unwrap_or_default();
    let row = &value[rows(panel.mode)][panel.selected];
    let target = || {
        panel
            .text
            .trim()
            .parse::<i64>()
            .ok()
            .or_else(|| row["character"].as_i64())
    };
    Some(match kind {
        "create" => {
            let mut values = panel.text.splitn(3, '|').map(str::trim);
            let name = values.next()?;
            let tag = values.next()?;
            let description = values.next().unwrap_or_default();
            (
                json!({"kind":kind,"name":name,"tag":tag,"description":description,"applications":true}),
                0,
            )
        }
        "apply" => (
            json!({"kind":kind,"clan":row["id"].as_str()?}),
            row["revision"].as_u64()?,
        ),
        "accept" | "decline" | "approve" | "reject" | "revoke" => (
            json!({"kind":kind,"ticket":row["id"].as_str()?}),
            row["revision"].as_u64()?,
        ),
        "invite" | "remove" | "transfer" => {
            (json!({"kind":kind,"target":target()?}), current_revision)
        }
        "officer" | "member" | "recruit" => (
            json!({"kind":"set_role","target":target()?,"role":kind}),
            current_revision,
        ),
        "settings" => (
            json!({
                "kind":kind,"description":panel.text.trim(),
                "emblem":value["clan"]["emblem"].as_str().unwrap_or("default"),
                "applications":value["clan"]["applications"].as_bool().unwrap_or(false)
            }),
            current_revision,
        ),
        "leave" | "dissolve" => (json!({"kind":kind}), current_revision),
        _ => return None,
    })
}

fn operation() -> u128 {
    let milliseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let mut entropy = [0; 16];
    #[cfg(not(target_arch = "wasm32"))]
    let _ = getrandom::fill(&mut entropy);
    #[cfg(target_arch = "wasm32")]
    {
        let crypto = js_sys::global();
        if let Ok(crypto) = js_sys::Reflect::get(&crypto, &"crypto".into())
            && let Ok(method) = js_sys::Reflect::get(&crypto, &"getRandomValues".into())
        {
            use wasm_bindgen::JsCast;
            if let Ok(method) = method.dyn_into::<js_sys::Function>() {
                let array = js_sys::Uint8Array::new_with_length(16);
                if method.call1(&crypto, &array).is_ok() {
                    array.copy_to(&mut entropy);
                }
            }
        }
    }
    let random = u128::from_be_bytes(entropy) & ((1 << 80) - 1);
    let body = random & !((0xf << 76) | (0b11 << 62));
    (milliseconds << 80) | (7 << 76) | (0b10 << 62) | body
}
