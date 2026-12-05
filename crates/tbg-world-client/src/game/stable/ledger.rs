//! Each Mount Stable card's own experience, read from the private stable ledger (ADR-0031).

use tbg_world_core::content::{ContentId, DefinitionKind};

use crate::game::{GameCatalog, GameFrame, i18n};

/// What the ledger holds for one mount key. A mount that has earned nothing is absent.
fn experience(frame: &GameFrame, catalog: &GameCatalog, key: &str) -> u32 {
    let Some(mount_ref) = catalog.0.content_ref(ContentId {
        kind: DefinitionKind::Mount,
        key,
    }) else {
        return 0;
    };
    frame
        .mount_experience
        .iter()
        .find(|row| row.mount_ref == mount_ref)
        .map_or(0, |row| row.experience)
}

/// ADR-0035: the individual's level, when the authority sent one for this coat.
fn level(frame: &GameFrame, catalog: &GameCatalog, key: &str) -> Option<u16> {
    let mount_ref = catalog.0.content_ref(ContentId {
        kind: DefinitionKind::Mount,
        key,
    })?;
    frame
        .mount_individuals
        .iter()
        .find(|row| row.mount_ref == mount_ref)
        .map(|row| row.level)
}

/// The card line: the individual's level first, then its experience; a line with Evolution
/// forms (the Raptor, ADR-0049 starters) also names the form its own experience has reached.
pub(super) fn caption(
    frame: &GameFrame,
    catalog: &GameCatalog,
    locale: i18n::Locale,
    key: &str,
) -> String {
    let line = experience_caption(frame, catalog, locale, key);
    match level(frame, catalog, key) {
        Some(level) if locale == i18n::Locale::PtBr => format!("Nv. {level}  ·  {line}"),
        Some(level) => format!("Lv. {level}  ·  {line}"),
        None => line,
    }
}

fn experience_caption(
    frame: &GameFrame,
    catalog: &GameCatalog,
    locale: i18n::Locale,
    key: &str,
) -> String {
    let earned = experience(frame, catalog, key);
    let stages = crate::game::catalog::line_forms(&catalog.0, key);
    if stages.is_empty() {
        return format!("XP {earned}");
    }
    let form = stages
        .iter()
        .take_while(|stage| stage.experience() <= earned)
        .count();
    format!("XP {earned}  ·  {}", i18n::form_name(locale, form))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::MountExperience;

    fn mount_ref(catalog: &GameCatalog, key: &str) -> u16 {
        catalog
            .0
            .content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key,
            })
            .unwrap()
    }

    #[test]
    fn adr0031_each_card_reads_its_own_mount_from_the_ledger() {
        let catalog = GameCatalog(std::sync::Arc::new(crate::game::catalog::load().unwrap()));
        let adult = catalog.0.mount().evolution()[0].experience();
        let frame = GameFrame {
            // The unit frame's value is the selected mount's and never leaks into other cards.
            experience: 45,
            mount_experience: vec![
                MountExperience {
                    mount_ref: mount_ref(&catalog, "starter-mount"),
                    experience: adult + 20,
                },
                MountExperience {
                    mount_ref: mount_ref(&catalog, "carnotaurus-forest"),
                    experience: 45,
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::EnUs, "starter-mount"),
            format!("XP {}  ·  Adult", adult + 20)
        );
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::PtBr, "starter-mount"),
            format!("XP {}  ·  Adulto", adult + 20)
        );
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::PtBr, "carnotaurus-forest"),
            "XP 45"
        );
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::PtBr, "ankylosaurus-moss"),
            "XP 0"
        );
    }
}
