//! Field-by-field recovery of a settings file that no longer parses as a whole.
//!
//! One unreadable value (a hand edit, a newer or older client's spelling) must not reset the
//! language, audio and camera choices stored beside it.

use serde_json::Value;

use super::SettingsState;

/// Keep every stored field that still parses, falling back to the default for the rest.
pub(super) fn recover(raw: &str) -> SettingsState {
    let Ok(Value::Object(stored)) = serde_json::from_str::<Value>(raw) else {
        return SettingsState::default();
    };
    let Ok(mut document) = serde_json::to_value(SettingsState::default()) else {
        return SettingsState::default();
    };
    merge_valid(&mut document, &stored, &mut Vec::new());
    serde_json::from_value(document).unwrap_or_default()
}

/// Overlay each stored field onto the document and keep it only if the document still parses.
/// A rejected object is retried one level down, so one bad camera value keeps the rest.
fn merge_valid(
    document: &mut Value,
    stored: &serde_json::Map<String, Value>,
    path: &mut Vec<String>,
) {
    for (key, value) in stored {
        path.push(key.clone());
        let previous = replace(document, path, value.clone());
        if serde_json::from_value::<SettingsState>(document.clone()).is_err() {
            restore(document, path, previous);
            if let Value::Object(inner) = value {
                merge_valid(document, inner, path);
            }
        }
        path.pop();
    }
}

fn parent<'a>(
    document: &'a mut Value,
    path: &[String],
) -> Option<&'a mut serde_json::Map<String, Value>> {
    let (_, ancestors) = path.split_last()?;
    ancestors
        .iter()
        .try_fold(document, |node, key| node.as_object_mut()?.get_mut(key))?
        .as_object_mut()
}

fn replace(document: &mut Value, path: &[String], value: Value) -> Option<Value> {
    let key = path.last()?.clone();
    parent(document, path)?.insert(key, value)
}

fn restore(document: &mut Value, path: &[String], previous: Option<Value>) {
    let (Some(key), Some(map)) = (path.last(), parent(document, path)) else {
        return;
    };
    match previous {
        Some(value) => map.insert(key.clone(), value),
        None => map.remove(key),
    };
}
