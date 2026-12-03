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

/// The card line: the starter also names the Evolution form its own experience has reached.
pub(super) fn caption(
    frame: &GameFrame,
    catalog: &GameCatalog,
    locale: i18n::Locale,
    key: &str,
) -> String {
    let earned = experience(frame, catalog, key);
    let starter = catalog.0.mount();
    let level = super::localize(locale, "Nível", "Level");
    if key != starter.key() {
        return format!("{level} 1  ·  XP {earned}");
    }
    let form = starter
        .evolution()
        .iter()
        .take_while(|stage| stage.experience() <= earned)
        .count();
    format!(
        "{level} {}  ·  XP {earned}  ·  {}",
        form + 1,
        i18n::form_name(locale, form)
    )
}

/// Use this mount's saved experience to select the same visible form as gameplay.
pub(super) fn preview_form(
    frame: &GameFrame,
    catalog: &GameCatalog,
    key: &str,
) -> Option<(u16, f32)> {
    let base = catalog.0.mount();
    let form = if key == base.key() {
        let earned = experience(frame, catalog, key);
        base.evolution()
            .iter()
            .take_while(|stage| stage.experience() <= earned)
            .last()
            .map_or(key, |stage| stage.key())
    } else {
        key
    };
    let ordinal = super::mount_ref(catalog, form)?;
    Some((
        ordinal,
        crate::game::catalog::presentation_scale(&catalog.0, ordinal),
    ))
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
            format!("Level 2  ·  XP {}  ·  Adult", adult + 20)
        );
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::PtBr, "starter-mount"),
            format!("Nível 2  ·  XP {}  ·  Adulto", adult + 20)
        );
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::PtBr, "carnotaurus-forest"),
            "Nível 1  ·  XP 45"
        );
        assert_eq!(
            caption(&frame, &catalog, i18n::Locale::PtBr, "ankylosaurus-moss"),
            "Nível 1  ·  XP 0"
        );
    }
}
