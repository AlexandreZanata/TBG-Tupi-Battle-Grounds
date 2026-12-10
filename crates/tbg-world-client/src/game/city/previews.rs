//! Illustrations drawn from the shipped equipment, fauna, inventory and quest catalogs.

use std::collections::BTreeSet;
use tbg_world_core::content::{PenPurpose, PenStatus, RanchSource};

use super::super::{
    hunter_bag::{item_icon, item_title},
    i18n::Locale,
};
use super::localized;
pub(super) struct Sample {
    pub image: String,
    pub title: String,
}
fn items(locale: Locale, ids: &[&str]) -> Vec<Sample> {
    ids.iter()
        .map(|k| Sample {
            image: item_icon(k).into(),
            title: item_title(locale, k).into(),
        })
        .collect()
}
fn sample(path: &str, title: &str) -> Sample {
    Sample {
        image: path.into(),
        title: title.into(),
    }
}
pub(super) fn samples(
    service: &str,
    tab: &str,
    l: Locale,
    ranch: Option<&RanchSource>,
) -> Vec<Sample> {
    let recipes = |keys: &[&str]| {
        super::super::hunter_bag::settlement_recipe_previews(l, keys)
            .into_iter()
            .map(|(image, title)| Sample { image, title })
            .collect()
    };
    match (service, tab) {
        ("weapon_workshop", "craft") => recipes(&[
            "frontier_weapon_recipe",
            "bacamarte_silex_recipe",
            "carabina_explorador_recipe",
        ]),
        ("mount_artisan", "recipes") => recipes(&[
            "reinforced_saddle_recipe",
            "carnotaurus_saddle_recipe",
            "ankylosaurus_saddle_recipe",
        ]),
        ("frontier_apothecary", "brew") => recipes(&["healing_herb_bundle"]),
        ("resource_market", _) | ("player_market", _) => {
            items(l, &["wood", "toxodon_hide", "animal_bone"])
        }
        ("weapon_workshop", "repair") => items(l, &["bacamarte_silex", "frontier_weapon"]),
        ("weapon_workshop", "upgrade") => items(l, &["frontier_weapon", "rare_fossil"]),
        ("weapon_workshop", _) => items(
            l,
            &["besta_tupi", "arco_longo_ipe", "mosquete_cacador_alfa"],
        ),
        ("frontier_forge", _) => items(l, &["animal_bone", "frontier_armor", "frontier_weapon"]),
        ("mount_artisan" | "mount_stable", "armor") => Vec::new(),
        ("mount_artisan" | "mount_stable", "accessories") => Vec::new(),
        ("grand_ranch", "exhibits") => ranch
            .into_iter()
            .flat_map(RanchSource::pens)
            .filter(|pen| pen.purpose() == PenPurpose::Exhibit && pen.status() == PenStatus::Open)
            .filter_map(|pen| pen.family())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|family| {
                use super::super::ranch::{family_name, family_portrait};
                sample(family_portrait(family), family_name(l, family))
            })
            .collect(),
        ("mount_artisan" | "mount_stable", "skins") => vec![
            sample(
                "ui/icons/carnotaurus_crimson.png",
                localized(l, "Carmesim", "Crimson"),
            ),
            sample(
                "ui/icons/ankylosaurus_iron.png",
                localized(l, "Ferro", "Iron"),
            ),
        ],
        ("mount_artisan" | "mount_stable", _) => items(
            l,
            &[
                "raptor_saddle",
                "parasaurolophus_saddle",
                "triceratops_saddle",
                "carnotaurus_saddle",
                "tyrannosaurus_saddle",
                "brontosaurus_saddle",
            ],
        ),
        ("explorer_lodge", "available") => super::super::hunter_bag::settlement_quest_names(l)
            .into_iter()
            .map(|title| Sample {
                image: "ui/map_icons/explorer_lodge.png".into(),
                title,
            })
            .collect(),
        ("ancestral_museum", "fossils" | "collections") => {
            items(l, &["rare_fossil", "animal_bone", "ancestral_relic"])
        }
        ("ancestral_museum", "bestiary") | ("world_event_center", "bosses") => vec![
            sample(
                "ui/icons/species_ancestral_brontosaurus.png",
                localized(l, "Brontossauro Ancestral", "Ancestral Brontosaurus"),
            ),
            sample(
                "ui/icons/species_tyrannosaurus_rex.png",
                "Tyrannosaurus rex",
            ),
        ],
        ("resource_farm", _) => items(l, &["plant_fiber", "wood", "healing_herb"]),
        ("training_ground", "targets" | "practice") => items(l, &["besta_tupi", "arco_longo_ipe"]),
        ("frontier_apothecary", _) => items(l, &["healing_herb", "stamina_tonic"]),
        _ => Vec::new(),
    }
}

/// Explain the selected future capability without projecting a balance, price, queue or outcome.
pub(super) fn purpose(service: &str, tab: &str, l: Locale) -> &'static str {
    let (pt, en) = match (service, tab) {
        // ADR-0052: every animal in an exhibit pen is a real individual on sale.
        ("grand_ranch", "exhibits") => (
            "Conheça as montarias pelas placas nas cercas. Consulte as ofertas com Tainá.",
            "Meet the displayed mounts at the fence plaques. Ask Tainá for current offers.",
        ),
        ("grand_ranch", "breeding") => (
            "O berçário está reservado para a futura criação de montarias.",
            "The nursery is reserved for future mount breeding.",
        ),
        ("resource_market", "buy") => (
            "Consulte materiais do comércio da fronteira.",
            "Browse goods from frontier merchants.",
        ),
        ("resource_market", "sell") => (
            "O comerciante poderá avaliar os materiais da sua bolsa.",
            "The merchant will be able to appraise materials from your bag.",
        ),
        (_, "barter") => (
            "Trocas entre materiais terão ofertas próprias deste balcão.",
            "This counter will offer exchanges between materials.",
        ),
        (_, "craft" | "recipes") => (
            "Conheça receitas e materiais registrados no catálogo da fronteira.",
            "Explore recipes and materials in the frontier catalog.",
        ),
        (_, "upgrade") => (
            "A melhoria utilizará o equipamento que você apresentar à oficina.",
            "Upgrades will use the equipment you bring to the workshop.",
        ),
        (_, "repair") => (
            "O armeiro poderá avaliar a durabilidade e reparar equipamentos.",
            "The gunsmith will be able to inspect durability and repair equipment.",
        ),
        (_, "refine") => (
            "Matérias-primas poderão ser refinadas para uso nas oficinas.",
            "Raw materials will be refined for use in workshops.",
        ),
        (_, "components") => (
            "Componentes preparados na forja abastecerão outras oficinas.",
            "Forged components will supply other workshops.",
        ),
        (_, "skins") => (
            "Consulte exemplos de pelagens de espécies catalogadas.",
            "Explore coat examples from catalogued species.",
        ),
        (_, "saddles") => (
            "Veja selas desenhadas para as diferentes espécies de montaria.",
            "See saddles designed for different mount species.",
        ),
        (_, "armor") => (
            "A bancada receberá proteções próprias para as montarias.",
            "This workbench will fit protective gear to mounts.",
        ),
        (_, "accessories") => (
            "Os acessórios ampliarão a personalização da montaria.",
            "Accessories will add new ways to customize a mount.",
        ),
        (_, "available") => (
            "Conheça missões do catálogo de exploradores.",
            "Browse missions from the explorer catalog.",
        ),
        (_, "in_progress") => (
            "Os objetivos aceitos poderão ser acompanhados neste quadro.",
            "This board will track the objectives you accept.",
        ),
        (_, "completed") => (
            "A cabana guardará o histórico de missões concluídas.",
            "The lodge will keep your record of completed missions.",
        ),
        (_, "my_clan") => (
            "A sede reunirá os membros e as informações do seu clã.",
            "The hall will bring together your clan’s members and records.",
        ),
        (_, "search") => (
            "A lista permitirá encontrar comunidades de exploradores.",
            "The directory will help explorers find a clan.",
        ),
        (_, "invites") => (
            "Convites recebidos serão consultados nesta mesa.",
            "This desk will hold your clan invitations.",
        ),
        (_, "ranking") => (
            "O quadro reunirá a classificação dos clãs.",
            "The board will display clan rankings.",
        ),
        (_, "find_group") => (
            "Expedições abertas poderão ser encontradas no quadro de partidas.",
            "The departure board will list expeditions looking for members.",
        ),
        (_, "create") => (
            "A central ajudará a organizar uma nova expedição.",
            "The center will help assemble a new expedition.",
        ),
        (_, "my_group") => (
            "A composição do grupo poderá ser acompanhada aqui.",
            "This desk will display your expedition party.",
        ),
        ("player_market", "buy") => (
            "Consulte exemplos de bens que circulam na fronteira.",
            "Browse examples of goods that circulate on the frontier.",
        ),
        (_, "list") => (
            "O balcão receberá anúncios de itens que você decidir vender.",
            "The counter will accept listings for items you choose to sell.",
        ),
        (_, "listings") => (
            "Seus anúncios poderão ser acompanhados nessa seção.",
            "This section will track your active listings.",
        ),
        (_, "history") => (
            "As negociações concluídas comporão seu histórico.",
            "Your completed trades will appear in this history.",
        ),
        (_, "harvest") => (
            "Veja recursos característicos dos canteiros e da despensa.",
            "See materials from the growing beds and storehouse.",
        ),
        (_, "orders") => (
            "Encomendas agrícolas terão pedidos e entregas identificáveis.",
            "Farm commissions will specify their materials and deliveries.",
        ),
        (_, "targets") => (
            "A área terá alvos dedicados à prática dos exploradores.",
            "The yard will provide dedicated practice targets.",
        ),
        (_, "practice") => (
            "Os exercícios terão regras próprias de treinamento.",
            "Drills will use dedicated training rules.",
        ),
        (_, "statistics") => (
            "O instrutor poderá acompanhar resultados de exercícios realizados.",
            "The instructor will track results from completed drills.",
        ),
        (_, "bestiary") => (
            "Veja espécies já identificadas nas regiões da fronteira.",
            "See species already identified in frontier regions.",
        ),
        (_, "fossils") => (
            "Compare vestígios e fósseis do catálogo de exploração.",
            "Compare remains and fossils in the exploration catalog.",
        ),
        (_, "collections") => (
            "A coleção reunirá descobertas de diferentes regiões.",
            "The collection will bring together discoveries from several regions.",
        ),
        (_, "achievements") => (
            "O museu reservará um registro para feitos dos exploradores.",
            "The museum will keep a record of explorer achievements.",
        ),
        ("explorer_tavern", "services") => (
            "O salão será um ponto de descanso e encontro.",
            "The common room will be a place to rest and meet.",
        ),
        (_, "social") => (
            "O salão reunirá atividades sociais da cidade.",
            "The common room will host the city’s social activities.",
        ),
        (_, "active") => (
            "O quadro identificará eventos em andamento quando houver programação.",
            "The notice board will show events when a schedule is active.",
        ),
        (_, "calendar") => (
            "A programação reunirá os próximos eventos da fronteira.",
            "The calendar will list upcoming frontier events.",
        ),
        (_, "bosses") => (
            "Consulte os titãs que já habitam as regiões selvagens.",
            "Explore the titans already living in the wilderness.",
        ),
        (_, "rewards") => (
            "Cada evento integrado informará suas próprias recompensas.",
            "Each integrated event will list its own rewards.",
        ),
        ("frontier_apothecary", "buy") => (
            "Veja os insumos de cura e vigor do catálogo.",
            "Browse healing and stamina supplies from the catalog.",
        ),
        (_, "brew") => (
            "As fórmulas usarão ingredientes e receitas da fronteira.",
            "Remedies will use frontier ingredients and recipes.",
        ),
        _ => (
            "A equipe está preparando este atendimento.",
            "The attendants are preparing this service.",
        ),
    };
    localized(l, pt, en)
}
