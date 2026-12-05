//! Each Casa da Montaria card's own lines, read from the individual the authority sent
//! (ADR-0031, ADR-0035, ADR-0052): two animals of one coat never share a level, experience or
//! saddle on screen.

use tbg_world_protocol::{INSTANCE_SADDLED, MountInstanceRow};

use crate::game::{GameCatalog, i18n, ranch::stock};

/// The coat key of the row's public ordinal.
pub(super) fn coat<'a>(catalog: &'a GameCatalog, row: &MountInstanceRow) -> Option<&'a str> {
    catalog.0.definition_id(row.mount_ref).map(|id| id.key)
}

/// Name, registry and rarity, level and experience, health and speed, and the saddle.
pub(super) fn lines(
    catalog: &GameCatalog,
    locale: i18n::Locale,
    row: &MountInstanceRow,
) -> [String; 5] {
    let pt = locale == i18n::Locale::PtBr;
    let name = coat(catalog, row).map_or_else(String::new, |key| stock::coat_name(locale, key));
    let speed = f32::from(row.step_cm) * 20.0 / 100.0;
    let (level, health, saddled, bare) = if pt {
        ("Nv.", "Vida", "Sela equipada", "Sem sela")
    } else {
        ("Lv.", "Health", "Saddle fitted", "No saddle")
    };
    [
        name,
        format!(
            "Nº {}  ·  {}",
            row.instance_id,
            stock::rarity(locale, row.rarity)
        ),
        format!(
            "{level} {}  ·  XP {}/{}",
            row.level, row.earned, row.to_next
        ),
        format!("{health} {}  ·  {speed:.1} m/s", row.max_hp),
        if row.flags & INSTANCE_SADDLED != 0 {
            saddled.to_owned()
        } else {
            bare.to_owned()
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::content::{ContentId, DefinitionKind};

    fn row(catalog: &GameCatalog, instance_id: u64, level: u16, earned: u32) -> MountInstanceRow {
        MountInstanceRow {
            instance_id,
            mount_ref: catalog
                .0
                .content_ref(ContentId {
                    kind: DefinitionKind::Mount,
                    key: "starter-mount",
                })
                .unwrap(),
            level,
            earned,
            to_next: 400,
            genes: [50; 4],
            quality_bps: 5000,
            rarity: 0,
            max_hp: 120,
            damage: 10,
            defense: 2,
            step_cm: 15,
            flags: 0,
        }
    }

    #[test]
    fn adr0052_two_raptors_of_one_coat_each_show_their_own_individual() {
        let catalog = GameCatalog(std::sync::Arc::new(crate::game::catalog::load().unwrap()));
        let starter = row(&catalog, 7, 4, 120);
        let bought = MountInstanceRow {
            flags: INSTANCE_SADDLED,
            ..row(&catalog, 31, 2, 15)
        };
        let a = lines(&catalog, i18n::Locale::PtBr, &starter);
        let b = lines(&catalog, i18n::Locale::PtBr, &bought);
        assert_eq!(a[0], b[0], "one coat, one name");
        assert_eq!(a[1], "Nº 7  ·  Comum");
        assert_eq!(a[2], "Nv. 4  ·  XP 120/400");
        assert_eq!(b[2], "Nv. 2  ·  XP 15/400");
        assert_eq!(
            (a[4].as_str(), b[4].as_str()),
            ("Sem sela", "Sela equipada")
        );
    }
}
