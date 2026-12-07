//! Inventory names, illustrations and field notes for the authoritative item, recipe and quest catalogs.

use super::Locale;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
pub(super) struct Item {
    pub id: String,
    pub name: String,
    pub category: String,
    pub max_stack: u16,
    pub base_value: u32,
    /// ECO03 presentation, absent on items from earlier bundles.
    #[serde(default)]
    pub name_pt: Option<String>,
    #[serde(default)]
    pub description_en: Option<String>,
    #[serde(default)]
    pub description_pt: Option<String>,
    #[serde(default)]
    pub rarity: u8,
    /// ECO06: what a healing consumable restores, and to whom (`human` or `mount`).
    #[serde(default)]
    pub heal_amount: u16,
    #[serde(default)]
    pub heal_target: Option<String>,
}
#[derive(Deserialize)]
pub(super) struct Amount {
    pub item_id: String,
    pub qty: u16,
}
#[derive(Deserialize)]
pub(super) struct Recipe {
    pub id: String,
    pub name: String,
    pub inputs: Vec<Amount>,
    pub output_item_id: String,
    pub output_qty: u16,
    pub cost_tokens: u32,
    pub required_level: u16,
}
/// A flattened view of a Chronicles quest for the hunter bag list (`ADR-0067`). The journal
/// reads the same catalog with full fidelity; this list only needs titles, goals and coins.
pub(super) struct Objective {
    pub kind: String,
    pub target_id: String,
    pub required_count: u16,
}
pub(super) struct Quest {
    pub id: String,
    pub name: String,
    pub name_pt: String,
    pub objectives: Vec<Objective>,
    pub reward_tokens: u32,
}
#[derive(Deserialize)]
struct RawLocalized {
    pt_br: String,
    en_us: String,
}
#[derive(Deserialize)]
struct RawObjective {
    kind: String,
    target: String,
    #[serde(default = "one")]
    count: u16,
}
#[derive(Deserialize)]
struct RawStep {
    objectives: Vec<RawObjective>,
}
#[derive(Default, Deserialize)]
struct RawReward {
    #[serde(default)]
    coins: u32,
}
#[derive(Deserialize)]
struct RawQuest {
    id: String,
    title: RawLocalized,
    steps: Vec<RawStep>,
    #[serde(default)]
    rewards: RawReward,
}
fn one() -> u16 {
    1
}
#[derive(Deserialize)]
struct Items {
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct Recipes {
    recipes: Vec<Recipe>,
}
#[derive(Deserialize)]
struct Quests {
    quests: Vec<RawQuest>,
}
pub(super) static ITEMS: LazyLock<Vec<Item>> = LazyLock::new(|| {
    serde_json::from_str::<Items>(include_str!(
        "../../../../../content/backend/items/items.json"
    ))
    .expect("bundled item catalog")
    .items
});
pub(super) static RECIPES: LazyLock<Vec<Recipe>> = LazyLock::new(|| {
    serde_json::from_str::<Recipes>(include_str!(
        "../../../../../content/backend/crafting_recipes/recipes.json"
    ))
    .expect("bundled recipe catalog")
    .recipes
});
/// Every Chronicles quest file under `content/backend/quests/` (the loader of the backend
/// catalog reads the same files; a unit test keeps this list complete).
const QUEST_FILES: [&str; 1] = [include_str!(
    "../../../../../content/backend/quests/ch01_first_steps.json"
)];
pub(super) static QUESTS: LazyLock<Vec<Quest>> = LazyLock::new(|| {
    QUEST_FILES
        .iter()
        .flat_map(|text| {
            serde_json::from_str::<Quests>(text)
                .expect("bundled quest catalog")
                .quests
        })
        .map(|q| Quest {
            id: q.id,
            name: q.title.en_us,
            name_pt: q.title.pt_br,
            objectives: q
                .steps
                .into_iter()
                .flat_map(|s| s.objectives)
                .map(|o| Objective {
                    kind: o.kind,
                    target_id: o.target,
                    required_count: o.count,
                })
                .collect(),
            reward_tokens: q.rewards.coins,
        })
        .collect()
});

pub(in crate::game) fn tr<'a>(locale: Locale, pt: &'a str, en: &'a str) -> &'a str {
    if locale == Locale::PtBr { pt } else { en }
}

pub(in crate::game) fn item_title<'a>(locale: Locale, key: &'a str) -> &'a str {
    let entry = ITEMS.iter().find(|i| i.id == key);
    let en = entry.map_or(key, |i| i.name.as_str());
    tr(
        locale,
        match key {
            "wood" => "Madeira da floresta",
            "animal_bone" => "Osso animal",
            "toxodon_hide" => "Couro de toxodonte",
            "capybara_pelt" => "Pele de capivara",
            "plant_fiber" => "Fibra vegetal",
            "rare_fossil" => "Fragmento de fóssil",
            "healing_herb" => "Erva medicinal",
            "besta_tupi" => "Besta Tupi",
            "bacamarte_silex" => "Bacamarte de sílex",
            "carabina_explorador" => "Carabina do explorador",
            "pistola_silex_dupla" => "Pistolas duplas de sílex",
            "arco_longo_ipe" => "Arco longo de ipê",
            "arco_explorador" => "Arco de explorador",
            "besta_aprendiz" => "Besta de aprendiz",
            "bacamarte_aprendiz" => "Bacamarte de aprendiz",
            "parasaurolophus_saddle" => "Sela de parasaurolophus",
            "triceratops_saddle" => "Sela de triceratops",
            "mosquete_cacador_alfa" => "Mosquete do caçador alfa",
            "frontier_weapon" => "Carabina de osso",
            "frontier_armor" => "Couraça da fronteira",
            "hunter_cloak" => "Manto do caçador",
            "bone_amulet" => "Amuleto de osso",
            "raptor_saddle" => "Sela de raptor",
            "reinforced_saddle" => "Sela reforçada",
            "carnotaurus_saddle" => "Sela de carnotauro",
            "ankylosaurus_saddle" => "Sela de anquilossauro",
            "tyrannosaurus_saddle" => "Sela de tiranossauro",
            "brontosaurus_saddle" => "Sela de brontossauro",
            "raptor_bone_barding" => "Barda de osso do raptor",
            "terror_bird_feather" => "Pena de ave do terror",
            "terror_bird_talon" => "Garra de ave do terror",
            "ancestral_relic" => "Relíquia ancestral",
            "frontier_token_pouch" => "Bolsa de fichas",
            "irritator_scute" => "Escama de irritador",
            "oxbow_alpha_tooth" => "Dente de alfa da várzea",
            "megatherium_hide" => "Pele de megatério",
            "highland_alpha_claw" => "Garra de alfa do planalto",
            _ => entry.and_then(|i| i.name_pt.as_deref()).unwrap_or(en),
        },
        en,
    )
}
/// ECO06: a healing consumable's amount and whether it heals a dinosaur (else the explorer).
pub(in crate::game) fn healing(key: &str) -> Option<(u16, bool)> {
    let item = ITEMS.iter().find(|i| i.id == key)?;
    (item.category == "Consumable" && item.heal_amount > 0).then(|| {
        (
            item.heal_amount,
            item.heal_target.as_deref() == Some("mount"),
        )
    })
}
pub(in crate::game) fn icon(key: &str) -> &'static str {
    if let Some(w) = crate::game::mount_profile::WEAPONS
        .iter()
        .find(|w| w.asset_id == key)
    {
        return w.icon_path;
    }
    match key {
        "wood" => "ui/field-kit/wood.png",
        "plant_fiber" => "ui/field-kit/plant_fiber.png",
        "healing_herb" => "ui/field-kit/healing_herb.png",
        "animal_bone" => "ui/field-kit/animal_bone.png",
        "capybara_pelt" => "ui/field-kit/capybara_pelt.png",
        "toxodon_hide" => "ui/field-kit/toxodon_hide.png",
        "rare_fossil" => "ui/field-kit/rare_fossil.png",
        "terror_bird_feather" => "ui/field-kit/terror_bird_feather.png",
        "terror_bird_talon" => "ui/field-kit/terror_bird_talon.png",
        "irritator_scute" => "ui/field-kit/irritator_scute.png",
        "oxbow_alpha_tooth" => "ui/field-kit/oxbow_alpha_tooth.png",
        "megatherium_hide" => "ui/field-kit/megatherium_hide.png",
        "highland_alpha_claw" => "ui/field-kit/highland_alpha_claw.png",
        "dinosaur_hide" => "ui/field-kit/dinosaur_hide.png",
        "osteoderm_fragment" => "ui/field-kit/osteoderm_fragment.png",
        "theropod_feather" => "ui/field-kit/theropod_feather.png",
        "shell_fragment" => "ui/field-kit/shell_fragment.png",
        "predator_tooth" => "ui/field-kit/predator_tooth.png",
        "treated_wood" => "ui/field-kit/treated_wood.png",
        "treated_leather" => "ui/field-kit/treated_leather.png",
        "reinforced_leather" => "ui/field-kit/reinforced_leather.png",
        "bone_plate" => "ui/field-kit/bone_plate.png",
        "fiber_rope" => "ui/field-kit/fiber_rope.png",
        "reinforced_bone_plate" => "ui/field-kit/reinforced_bone_plate.png",
        "iron_ore" => "ui/field-kit/iron_ore.png",
        "iron_ingot" => "ui/field-kit/iron_ingot.png",
        "metal_fittings" => "ui/field-kit/metal_fittings.png",
        "metal_plate" => "ui/field-kit/metal_plate.png",
        "ancestral_relic" => "ui/field-kit/ancestral_relic.png",
        "frontier_armor" => "ui/field-kit/frontier_armor.png",
        "frontier_token_pouch" => "ui/field-kit/frontier_token_pouch.png",
        "stamina_tonic" => "ui/field-kit/stamina_tonic.png",
        "frontier_weapon" => "ui/field-kit/frontier_weapon.png",
        "hunter_cloak" => "ui/field-kit/hunter_cloak.png",
        "bone_amulet" => "ui/field-kit/bone_amulet.png",
        "raptor_saddle" => "ui/field-kit/raptor_saddle.png",
        "reinforced_saddle" => "ui/field-kit/reinforced_saddle.png",
        "carnotaurus_saddle" => "ui/field-kit/carnotaurus_saddle.png",
        "ankylosaurus_saddle" => "ui/field-kit/ankylosaurus_saddle.png",
        "parasaurolophus_saddle" => "ui/field-kit/parasaurolophus_saddle.png",
        "triceratops_saddle" => "ui/field-kit/triceratops_saddle.png",
        "tyrannosaurus_saddle" => "ui/field-kit/tyrannosaurus_saddle.png",
        "brontosaurus_saddle" => "ui/field-kit/brontosaurus_saddle.png",
        "raptor_bone_barding" => "ui/field-kit/raptor_bone_barding.png",
        "mount_healing_balm" => "ui/field-kit/mount_healing_balm.png",
        "mount_restorative_tonic" => "ui/field-kit/mount_restorative_tonic.png",
        "hardwood" => "ui/field-kit/hardwood.png",
        "plant_resin" => "ui/field-kit/plant_resin.png",
        "tree_bark" => "ui/field-kit/tree_bark.png",
        "charcoal" => "ui/field-kit/charcoal.png",
        "raw_stone" => "ui/field-kit/raw_stone.png",
        "cut_stone" => "ui/field-kit/cut_stone.png",
        "flint" => "ui/field-kit/flint.png",
        "basalt_block" => "ui/field-kit/basalt_block.png",
        "limestone" => "ui/field-kit/limestone.png",
        "mineral_fragments" => "ui/field-kit/mineral_fragments.png",
        "copper_ore" => "ui/field-kit/copper_ore.png",
        "rare_minerals" => "ui/field-kit/rare_minerals.png",
        "crystal_shard" => "ui/field-kit/crystal_shard.png",
        "fine_leather" => "ui/field-kit/fine_leather.png",
        "leather_strips" => "ui/field-kit/leather_strips.png",
        "leather_components" => "ui/field-kit/leather_components.png",
        "rustic_cloth" => "ui/field-kit/rustic_cloth.png",
        "fine_cloth" => "ui/field-kit/fine_cloth.png",
        "seeds" => "ui/field-kit/seeds.png",
        "animal_feed" => "ui/field-kit/animal_feed.png",
        // ADR-0056: every wearable has its ART-017 icon.
        _ => crate::appearance::wear::wear_catalog()
            .item(key)
            .map_or("ui/field-kit/unknown.png", |item| item.icon.as_str()),
    }
}
pub(super) fn recipe_title(locale: Locale, r: &Recipe) -> &str {
    if locale == Locale::EnUs {
        return &r.name;
    }
    match r.id.as_str() {
        "upgrade_frontier_weapon" => "Afiar a carabina de osso",
        _ => item_title(locale, &r.output_item_id),
    }
}
pub(super) fn quest_title(locale: Locale, q: &Quest) -> &str {
    tr(locale, &q.name_pt, &q.name)
}
pub(super) fn category(locale: Locale, kind: &str) -> &str {
    match kind {
        "Resource" => tr(locale, "Recurso", "Resource"),
        "Consumable" => tr(locale, "Consumível", "Consumable"),
        "RareCollectible" => tr(locale, "Colecionável raro", "Rare collectible"),
        "Weapon" => tr(locale, "Arma", "Weapon"),
        "Armor" => tr(locale, "Armadura", "Armor"),
        "MountEquipment" => tr(locale, "Equipamento de montaria", "Mount equipment"),
        _ => tr(locale, "Equipamento", "Equipment"),
    }
}
