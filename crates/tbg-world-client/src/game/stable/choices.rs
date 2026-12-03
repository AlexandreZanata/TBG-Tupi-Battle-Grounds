//! Project stable options from authored definitions and the private ownership response.

use tbg_world_core::content::{MountCustomizationCatalog, MountRarity, MountSkinTarget, MountSlot};
use tbg_world_protocol::{MountAction, MountCustomizationView, MountSkinOption};

use super::{Choice, Control, OPTIONS_PER_PAGE, StableUiState, Tab, localize};
use crate::game::i18n::Locale;

pub(super) struct Options<'a> {
    catalog: &'a MountCustomizationCatalog,
    form: &'a str,
    private: Option<&'a MountCustomizationView>,
    pub rows: Vec<Choice>,
}

impl<'a> Options<'a> {
    pub fn new(
        catalog: &'a MountCustomizationCatalog,
        form: &'a str,
        private: Option<&'a MountCustomizationView>,
        tab: Tab,
    ) -> Self {
        let rows = match tab {
            Tab::Skins => std::iter::once(Choice::Skin(0))
                .chain(
                    catalog
                        .skins
                        .iter()
                        .filter(|def| {
                            def.target == MountSkinTarget::Body && catalog.skin_fits(def, form)
                        })
                        .map(|def| Choice::Skin(def.ordinal)),
                )
                .collect(),
            Tab::Saddles => {
                let mut rows = vec![Choice::Saddle(0)];
                rows.extend(
                    catalog
                        .equipment
                        .iter()
                        .filter(|def| def.slot == MountSlot::Saddle && catalog.fits(def, form))
                        .map(|def| Choice::Saddle(def.ordinal)),
                );
                let finishes = catalog
                    .skins
                    .iter()
                    .filter(|def| {
                        def.target == MountSkinTarget::Saddle && catalog.skin_fits(def, form)
                    })
                    .map(|def| Choice::SaddleSkin(def.ordinal));
                rows.extend(finishes);
                if rows
                    .iter()
                    .any(|choice| matches!(choice, Choice::SaddleSkin(_)))
                {
                    rows.push(Choice::SaddleSkin(0));
                }
                rows
            }
            _ => Vec::new(),
        };
        Self {
            catalog,
            form,
            private,
            rows,
        }
    }

    pub fn row(&self, page: usize, index: usize) -> Option<Choice> {
        self.rows.get(page * OPTIONS_PER_PAGE + index).copied()
    }

    fn skin_option(&self, id: u16) -> Option<&MountSkinOption> {
        self.private?
            .skins
            .iter()
            .find(|skin| skin.definition == id)
    }

    fn equipped(&self, choice: Choice) -> bool {
        self.private.is_some_and(|view| match choice {
            Choice::Skin(id) => view.style.skin == id,
            Choice::Saddle(id) => view.style.saddle == id,
            Choice::SaddleSkin(id) => view.style.saddle_skin == id,
        })
    }

    pub fn apply(&self, choice: Choice) -> Option<MountAction> {
        if self.equipped(choice) || !self.rows.contains(&choice) {
            return None;
        }
        let view = self.private.filter(|view| view.style.revision > 0)?;
        match choice {
            Choice::Skin(0) => Some(MountAction::ApplySkin(0)),
            Choice::Saddle(0) => Some(MountAction::Unequip(MountSlot::Saddle as u8)),
            Choice::SaddleSkin(0) => Some(MountAction::ApplySaddleSkin(0)),
            Choice::Saddle(id) => {
                view.items
                    .iter()
                    .find(|item| item.definition == id)
                    .map(|item| MountAction::Equip {
                        instance: item.instance,
                        definition: id,
                    })
            }
            Choice::Skin(id) | Choice::SaddleSkin(id) => {
                let skin = self.skin_option(id)?;
                match choice {
                    Choice::Skin(_) if skin.unlocked => Some(MountAction::ApplySkin(id)),
                    Choice::SaddleSkin(_) if skin.unlocked => {
                        Some(MountAction::ApplySaddleSkin(id))
                    }
                    _ if skin.has_token => Some(MountAction::UnlockSkin(id)),
                    _ => None,
                }
            }
        }
    }

    pub fn name(&self, choice: Choice, locale: Locale) -> String {
        let title = match choice {
            Choice::Skin(0) => localize(locale, "Pele natural", "Natural skin"),
            Choice::Saddle(0) => localize(locale, "Sela básica", "Basic saddle"),
            Choice::SaddleSkin(0) => localize(locale, "Couro original", "Original leather"),
            Choice::Saddle(id) => self
                .catalog
                .equipment(id)
                .map_or("", |def| localize(locale, &def.name_pt_br, &def.name_en_us)),
            Choice::Skin(id) | Choice::SaddleSkin(id) => self
                .catalog
                .skin(id)
                .map_or("", |def| localize(locale, &def.name_pt_br, &def.name_en_us)),
        };
        let status = if self.equipped(choice) {
            localize(locale, "em uso", "equipped")
        } else if self.private.is_none() {
            ""
        } else {
            match self.apply(choice) {
                Some(MountAction::UnlockSkin(_)) => localize(locale, "desbloqueável", "can unlock"),
                Some(_) => localize(locale, "disponível", "available"),
                None => localize(locale, "prévia", "preview"),
            }
        };
        if status.is_empty() {
            title.to_owned()
        } else {
            format!("{title} · {status}")
        }
    }

    pub fn icon(&self, choice: Choice) -> Option<&str> {
        match choice {
            Choice::Saddle(ordinal) => self.catalog.equipment(ordinal)?.icon.as_deref(),
            Choice::Skin(ordinal) | Choice::SaddleSkin(ordinal) => {
                self.catalog.skin(ordinal)?.icon.as_deref()
            }
        }
    }

    pub fn detail(&self, choice: Choice, locale: Locale) -> Option<(String, MountRarity)> {
        match choice {
            Choice::Skin(0) | Choice::Saddle(0) | Choice::SaddleSkin(0) => None,
            Choice::Saddle(id) => self.catalog.equipment(id).map(|def| {
                let level = localize(locale, "Nível exigido", "Required level");
                (
                    format!(
                        "{} · {level} {}\n{}",
                        rarity(def.rarity, locale),
                        def.required_level,
                        def.description(locale == Locale::PtBr)
                    ),
                    def.rarity,
                )
            }),
            Choice::Skin(id) | Choice::SaddleSkin(id) => self.catalog.skin(id).map(|def| {
                (
                    format!(
                        "{}\n{}",
                        rarity(def.rarity, locale),
                        def.description(locale == Locale::PtBr)
                    ),
                    def.rarity,
                )
            }),
        }
    }

    pub fn active_mount_name(&self, key: &str, locale: Locale) -> String {
        if key == "starter-mount" {
            localize(locale, "Raptor da Floresta", "Forest Raptor").to_owned()
        } else {
            crate::game::i18n::display_name(locale, key)
        }
    }

    pub fn species(&self, locale: Locale) -> Option<&str> {
        let id = self.catalog.family(self.form)?.id.as_str();
        Some(match id {
            "raptor" => "Raptor",
            "carnotaurus" => localize(locale, "Carnotauro", "Carnotaurus"),
            "ankylosaurus" => localize(locale, "Anquilossauro", "Ankylosaurus"),
            _ => id,
        })
    }
}

pub(super) fn caption(
    control: Control,
    state: &StableUiState,
    options: &Options,
    locale: Locale,
) -> String {
    let label = match control {
        Control::Tab(tab) => tab.label(locale),
        Control::Row(index) => {
            return options
                .row(state.page, index)
                .map_or_else(String::new, |choice| options.name(choice, locale));
        }
        Control::Previous => localize(locale, "Anterior", "Previous"),
        Control::Next => localize(locale, "Próxima", "Next"),
        Control::Apply => match state.selection.and_then(|choice| options.apply(choice)) {
            Some(MountAction::UnlockSkin(_)) => localize(locale, "Desbloquear", "Unlock"),
            Some(MountAction::Equip { .. }) => localize(locale, "Equipar", "Equip"),
            Some(MountAction::Unequip(_)) => localize(locale, "Remover sela", "Remove saddle"),
            _ => localize(locale, "Aplicar", "Apply"),
        },
        Control::Restore => localize(locale, "Restaurar padrão", "Restore defaults"),
        Control::UseMount => localize(locale, "Usar montaria", "Use mount"),
        Control::Retry => localize(locale, "Tentar novamente", "Retry"),
        Control::Compare if state.compare => localize(locale, "Ver prévia", "Show preview"),
        Control::Compare => localize(locale, "Comparar com atual", "Compare equipped"),
        Control::Inspect(_) => "",
    };
    label.to_owned()
}

pub(super) fn visible(
    control: Control,
    state: &StableUiState,
    options: &Options,
    active: Option<&str>,
) -> bool {
    match control {
        Control::Row(index) => options.row(state.page, index).is_some(),
        Control::Previous => state.page > 0,
        Control::Next => (state.page + 1) * OPTIONS_PER_PAGE < options.rows.len(),
        Control::Apply => state
            .selection
            .and_then(|choice| options.apply(choice))
            .is_some(),
        Control::Restore => state
            .view
            .as_ref()
            .is_some_and(|view| view.style.customized()),
        Control::UseMount => state.tab == Tab::Mount && state.inspected != active,
        Control::Retry => state.requests.timed_out(),
        Control::Compare => state.selection.is_some(),
        Control::Tab(_) | Control::Inspect(_) => true,
    }
}

pub(super) fn selected(control: Control, state: &StableUiState, options: &Options) -> bool {
    match control {
        Control::Inspect(key) => state.inspected == Some(key),
        Control::Tab(tab) => state.tab == tab,
        Control::Row(index) => state
            .selection
            .is_some_and(|choice| options.row(state.page, index) == Some(choice)),
        Control::Compare => state.compare,
        _ => false,
    }
}

pub(super) fn detail(
    state: &StableUiState,
    options: &Options,
    locale: Locale,
    is_active: bool,
) -> (String, Option<MountRarity>) {
    if let Some((label, rarity)) = state
        .selection
        .and_then(|choice| options.detail(choice, locale))
    {
        return (label, Some(rarity));
    }
    let text = match state.tab {
        Tab::Mount => return (mount_details(state, options, locale, is_active), None),
        Tab::Skins => localize(
            locale,
            "Selecione uma pele para experimentar",
            "Select a skin to preview",
        ),
        Tab::Saddles => localize(
            locale,
            "Selecione uma sela ou acabamento para experimentar",
            "Select a saddle or finish to preview",
        ),
        Tab::Armor => localize(
            locale,
            "Cabeça · Corpo · Pernas\nEquipamentos futuros",
            "Head · Body · Legs\nFuture equipment",
        ),
        Tab::Accessories => localize(
            locale,
            "Cauda · Acessório\nEquipamentos futuros",
            "Tail · Accessory\nFuture equipment",
        ),
    };
    (text.to_owned(), None)
}

fn mount_details(
    state: &StableUiState,
    options: &Options,
    locale: Locale,
    is_active: bool,
) -> String {
    use crate::game::{
        i18n::{TextKey, stable_role, tr},
        mount_profile::STABLE_MOUNTS,
    };
    let Some(card) = STABLE_MOUNTS
        .iter()
        .find(|mount| Some(mount.catalog_key) == state.inspected)
    else {
        return String::new();
    };
    let role = match options
        .catalog
        .family(options.form)
        .map(|family| family.id.as_str())
    {
        Some("raptor") => stable_role(locale, 0),
        Some("carnotaurus") => stable_role(locale, 1),
        Some("ankylosaurus") => stable_role(locale, 2),
        _ => "",
    };
    let speed = card
        .speed_label
        .replace("Vel.", tr(locale, TextKey::StableSpeedPrefix));
    let status = if is_active {
        localize(locale, "Montaria ativa", "Active mount")
    } else {
        tr(locale, TextKey::StableSubtitle)
    };
    format!(
        "{role}
{} · {speed}

{status}",
        card.hp_label
    )
}

fn rarity(rarity: MountRarity, locale: Locale) -> &'static str {
    let (pt, en) = match rarity {
        MountRarity::Common => ("Comum", "Common"),
        MountRarity::Uncommon => ("Incomum", "Uncommon"),
        MountRarity::Rare => ("Raro", "Rare"),
        MountRarity::Epic => ("Épico", "Epic"),
        MountRarity::Legendary => ("Lendário", "Legendary"),
        MountRarity::Mythic => ("Mítico", "Mythic"),
    };
    localize(locale, pt, en)
}

pub(super) fn rarity_color(rarity: MountRarity) -> bevy::prelude::Color {
    use bevy::prelude::Color;
    let [r, g, b] = match rarity {
        MountRarity::Common => [191, 192, 192],
        MountRarity::Uncommon => [139, 200, 116],
        MountRarity::Rare => [123, 178, 242],
        MountRarity::Epic => [188, 149, 242],
        MountRarity::Legendary => [241, 198, 110],
        MountRarity::Mythic => [239, 123, 116],
    };
    Color::srgb_u8(r, g, b)
}

#[cfg(test)]
mod tests {
    use tbg_world_core::content::Catalog;
    use tbg_world_protocol::{MountResult, MountStyle};

    use super::*;

    #[test]
    fn locked_skin_can_be_previewed_before_its_unlock_intention_is_available() {
        let game = Catalog::shipped().unwrap();
        let mount = game.mount();
        let catalog = mount.customization();
        let skin = catalog
            .skins
            .iter()
            .find(|skin| {
                skin.target == MountSkinTarget::Body && catalog.skin_fits(skin, mount.key())
            })
            .unwrap();
        let choice = Choice::Skin(skin.ordinal);
        let mut view = MountCustomizationView {
            client_seq: 1,
            mount_ref: 1,
            status: MountResult::Ready,
            style: MountStyle {
                revision: 1,
                ..Default::default()
            },
            items: Vec::new(),
            skins: vec![MountSkinOption {
                definition: skin.ordinal,
                unlocked: false,
                has_token: false,
            }],
        };

        let locked = Options::new(catalog, mount.key(), Some(&view), Tab::Skins);
        assert!(locked.rows.contains(&choice));
        assert_eq!(locked.apply(choice), None);

        view.skins[0].has_token = true;
        let token = Options::new(catalog, mount.key(), Some(&view), Tab::Skins);
        assert_eq!(
            token.apply(choice),
            Some(MountAction::UnlockSkin(skin.ordinal))
        );

        view.skins[0].unlocked = true;
        let collected = Options::new(catalog, mount.key(), Some(&view), Tab::Skins);
        assert_eq!(
            collected.apply(choice),
            Some(MountAction::ApplySkin(skin.ordinal))
        );
    }
}
