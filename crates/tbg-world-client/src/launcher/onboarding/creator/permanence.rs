//! The appearance catalog's permanence lists: what stays fixed and what a barber may change.

use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize, Default)]
pub(super) struct Permanence {
    pub(super) permanent: Vec<String>,
    pub(super) groomable: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    permanence: Permanence,
}

// The client catalog view does not carry these lists; reading them here keeps the notice in
// step with the file the server and the factory read. An unreadable section leaves both lists
// empty, so the notice falls back to "permanent" wording and never promises a later change.
static PERMANENCE: LazyLock<Permanence> = LazyLock::new(|| {
    serde_json::from_str::<File>(include_str!(
        "../../../../../../content/appearance/catalog.json"
    ))
    .map(|file| file.permanence)
    .unwrap_or_default()
});

pub(super) fn permanence() -> &'static Permanence {
    &PERMANENCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0044_catalog_names_the_groomable_features() {
        let lists = permanence();
        assert!(lists.permanent.iter().any(|id| id == "face"));
        assert!(lists.groomable.iter().any(|id| id == "hair_style"));
    }
}
