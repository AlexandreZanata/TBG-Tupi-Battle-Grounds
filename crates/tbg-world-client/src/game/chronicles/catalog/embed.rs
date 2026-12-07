//! The Chronicles catalog files the client embeds (`ADR-0067` §6): texts and waypoints never travel
//! on the wire. Every `content/backend/quests/*.json` must be listed here; the test below reads the
//! directory and fails on a file that is not embedded.

/// `quests/meta.json`: chapters, trust levels, titles and contract limits.
pub(super) const META: &str = include_str!("../../../../../../content/backend/quests/meta.json");

/// Every quest file, by file name. Add new files here (and only here).
pub(super) const QUEST_FILES: &[(&str, &str)] = &[(
    "ch01_first_steps.json",
    include_str!("../../../../../../content/backend/quests/ch01_first_steps.json"),
)];

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0067 §6: the client must embed every catalog file, or a quest shows as an id.
    #[test]
    fn adr0067_every_quest_file_is_embedded() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/backend/quests");
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .expect("quest catalog directory")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".json") && name != "meta.json")
            .collect();
        on_disk.sort();
        let mut embedded: Vec<String> = QUEST_FILES.iter().map(|(n, _)| (*n).to_owned()).collect();
        embedded.sort();
        assert_eq!(
            on_disk, embedded,
            "list every content/backend/quests/*.json in chronicles/catalog/embed.rs"
        );
    }
}
