//! ADR-0067 world-content contract: Aruan's Apprentice Lodge and the `quests` capability.

use std::collections::BTreeSet;

use tbg_world_core::{
    Position, Reputation,
    content::{CHRONICLES_REVISION, CREATURE_EXPANSION_REVISION, Catalog, ServiceAvailability},
    navigation::NavGrid,
};

const REPUTATIONS: [Reputation; 5] = [
    Reputation::Citizen,
    Reputation::Vigilante,
    Reputation::Outsider,
    Reputation::Fugitive,
    Reputation::Bandit,
];

#[test]
fn adr0067_c_e01_aruan_stands_at_the_apprentice_lodge_and_hosts_quests() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    // Later revisions keep the lodge; ADR-0070 (revision 31) adds the arena residents and
    // ADR-0071 (revision 32) the Creature Lab expansion species.
    assert!(catalog.revision() >= CHRONICLES_REVISION);
    assert_eq!(catalog.revision(), CREATURE_EXPANSION_REVISION);
    let city = catalog.region("beginners-city").expect("beginners-city");
    let services = city.settlement_services();
    assert_eq!(
        services.len(),
        1,
        "Aruan is the only Beginners' City resident"
    );
    let lodge = &services[0];
    assert_eq!(lodge.id, "apprentice_lodge");
    assert_eq!(lodge.structure_id, "bc_lodge");
    assert_eq!(lodge.npc.id, "resident-aruan");
    assert_eq!(lodge.npc.name, "Aruan");
    assert_eq!(lodge.npc.role.pt_br, "Mestre dos Aprendizes");
    assert_eq!(lodge.npc.role.en_us, "Master of Apprentices");
    assert_eq!(lodge.npc.animation, "idle");
    assert!(lodge.offers("quests"));

    // The model is one an existing resident already wears; no new asset is invented.
    let known_models: BTreeSet<&str> = catalog
        .regions()
        .iter()
        .filter(|r| r.key() != "beginners-city")
        .flat_map(|r| r.settlement_services())
        .map(|s| s.npc.model.as_str())
        .collect();
    assert!(known_models.contains(lodge.npc.model.as_str()));

    // The counter is a bounded map place in the safe zone, reachable on foot and mounted
    // from the Apprentice Plaza where new explorers spawn.
    let place = city.settlement_place(lodge).expect("marker");
    assert_eq!(place.id, "beginners-aruan");
    assert!((100..=500).contains(&place.radius_cm));
    assert!(!place.pt_br.trim().is_empty() && !place.en_us.trim().is_empty());
    let counter = place.position();
    assert_eq!(
        city.settlement_at(counter).map(|s| s.id.as_str()),
        Some("apprentice_lodge")
    );
    let npc = Position::new(lodge.npc.x_cm, lodge.npc.z_cm);
    assert!(city.is_safe_zone(counter) && city.is_safe_zone(npc));
    let grid = NavGrid::build(city, 150);
    let plaza = city.default_spawn_position();
    let route = grid.route(city, plaza, counter).expect("plaza to Aruan");
    assert_eq!(route.last(), Some(&counter));
    // The plaza itself stays free of counters.
    assert!(city.settlement_at(Position::new(0, 0)).is_none());
}

#[test]
fn adr0067_quests_capability_never_narrows_who_a_counter_serves() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let mut hosts = 0;
    for region in catalog.regions() {
        for service in region.settlement_services() {
            let Some(quests) = service.capabilities.iter().find(|c| c.id == "quests") else {
                continue;
            };
            hosts += 1;
            assert_eq!(quests.availability, ServiceAvailability::Available);
            assert_eq!(quests.label.pt_br, "Missões");
            assert_eq!(quests.label.en_us, "Quests");
            for reputation in REPUTATIONS {
                let others = service
                    .capabilities
                    .iter()
                    .filter(|c| {
                        c.id != "quests" && c.availability == ServiceAvailability::Available
                    })
                    .all(|c| c.admits(reputation));
                assert_eq!(
                    service.admits(reputation),
                    others,
                    "{}: quests changed who the counter serves",
                    service.id
                );
            }
        }
    }
    // Aruan, twenty Explorer City residents (all but the future player market), the three
    // regional establishments and the three Ancestral Arena residents (ADR-0070).
    assert_eq!(hosts, 27);
}
