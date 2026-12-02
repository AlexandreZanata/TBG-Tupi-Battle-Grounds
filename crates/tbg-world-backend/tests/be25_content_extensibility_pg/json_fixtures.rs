//! JSON-only fixture authoring helpers for adding a 3rd region, new mob, and new weapon (`BE25` F8).

use std::fs;
use std::path::Path;

use tbg_world_backend::ids::{hex_encode, sha256_bytes};

pub fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let target = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir_recursive(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn refresh_backend_manifest(backend_dir: &Path, new_revision: u32) {
    let manifest_path = backend_dir.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest["revision"] = serde_json::json!(new_revision);
    for file in manifest["files"].as_array_mut().unwrap() {
        let rel = file["path"].as_str().unwrap().to_string();
        let bytes = fs::read(backend_dir.join(&rel)).unwrap();
        file["bytes"] = serde_json::json!(bytes.len());
        file["sha256"] = serde_json::json!(hex_encode(&sha256_bytes(&bytes)));
    }
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
}

/// Applies ONLY JSON edits to a temporary copy of `content/` and `content/backend/`:
/// adds 1 new region (`serra-dourada`), 1 new mob (`serra-boar` / `serra_boar`),
/// and 1 new weapon (`lanca_serra`) + its crafting recipe (`craft_lanca_serra`).
pub fn author_test_content_json_only(world_dir: &Path, backend_dir: &Path) {
    let serra_region = serde_json::json!({
        "schema_version": 1,
        "id": "serra-dourada",
        "bounds": { "min_x_cm": -4000, "min_z_cm": -4000, "max_x_cm": 4000, "max_z_cm": 4000 },
        "default_spawn_pad": "serra-arrival",
        "obstacles": [],
        "spawn_pads": [
            {
                "id": "serra-arrival",
                "role": "arrival",
                "bounds": { "min_x_cm": -200, "min_z_cm": -200, "max_x_cm": 200, "max_z_cm": 200 }
            },
            {
                "id": "serra-ridge",
                "role": "herd_home",
                "bounds": { "min_x_cm": 1200, "min_z_cm": 1000, "max_x_cm": 1600, "max_z_cm": 1400 }
            }
        ],
        "passages": [
            {
                "id": "capital-return",
                "trigger": { "min_x_cm": -3800, "min_z_cm": -200, "max_x_cm": -3400, "max_z_cm": 200 },
                "destination_region": "capital",
                "destination_pad": "capital-arrival"
            }
        ],
        "water": [],
        "species": [
            {
                "id": "serra-boar",
                "temperament": "defensive",
                "step_cm": 7,
                "run_step_cm": 15,
                "footprint_half_extent_cm": 45,
                "body_half_length_cm": 72,
                "body_half_width_cm": 30,
                "max_hp": 45,
                "experience": 45,
                "companions": [],
                "attack": { "range_cm": 45, "damage_hp": 7, "cooldown_ticks": 30 },
                "tuning": {
                    "graze_ticks": 80,
                    "wander_ticks": 40,
                    "flee_ticks": 0,
                    "alarm_cm": 900,
                    "pursue_ticks": 100,
                    "aggro_cm": 0,
                    "corpse_ticks": 60
                }
            }
        ],
        "territories": [
            {
                "id": "serra-ridge",
                "home_pad": "serra-ridge",
                "habitat_half_extent_cm": 700,
                "spread_cm": 350,
                "spawn_interval_ticks": 40,
                "residents": [
                    { "species": "serra-boar", "count": 4, "respawn_ticks": 300 }
                ]
            }
        ]
    });
    let serra_path = world_dir.join("regions/serra-dourada.json");
    let serra_bytes = serde_json::to_vec_pretty(&serra_region).unwrap();
    fs::write(&serra_path, &serra_bytes).unwrap();

    let cat_path = world_dir.join("catalog.json");
    let mut cat: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&cat_path).unwrap()).unwrap();
    cat["revision"] = serde_json::json!(6);
    let entries = cat["entries"].as_array_mut().unwrap();
    entries.push(serde_json::json!({
        "path": "regions/serra-dourada.json",
        "kind": "region",
        "id": "serra-dourada",
        "sha256": hex_encode(&sha256_bytes(&serra_bytes))
    }));
    entries.sort_by(|a, b| {
        let ka = (a["kind"].as_str().unwrap(), a["id"].as_str().unwrap());
        let kb = (b["kind"].as_str().unwrap(), b["id"].as_str().unwrap());
        ka.cmp(&kb)
    });
    fs::write(&cat_path, serde_json::to_string_pretty(&cat).unwrap()).unwrap();

    let items_path = backend_dir.join("items/items.json");
    let mut items_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&items_path).unwrap()).unwrap();
    items_doc["items"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "lanca_serra",
            "name": "Lanca da Serra",
            "category": "Weapon",
            "stackable": false,
            "max_stack": 1,
            "base_value": 150,
            "required_level": 1,
            "bind_policy": "BindOnEquip",
            "equip_slot": "Weapon",
            "max_durability": 130,
            "attack_bonus": 12,
            "defense_bonus": 1,
            "hp_bonus": 0,
            "speed_bonus_bps": 100,
            "range_cm": 900,
            "cooldown_ticks": 24,
            "reload_ticks": 14,
            "visual_asset_id": "besta_tupi",
            "placeholder_visual": false
        }));
    fs::write(
        &items_path,
        serde_json::to_string_pretty(&items_doc).unwrap(),
    )
    .unwrap();

    let recipes_path = backend_dir.join("crafting_recipes/recipes.json");
    let mut recipes_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&recipes_path).unwrap()).unwrap();
    recipes_doc["recipes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "craft_lanca_serra",
            "name": "Craft Lanca da Serra",
            "required_level": 1,
            "station_id": "capital_workbench",
            "inputs": [
                { "item_id": "wood", "qty": 2 },
                { "item_id": "animal_bone", "qty": 2 }
            ],
            "cost_tokens": 25,
            "output_item_id": "lanca_serra",
            "output_qty": 1,
            "upgrade_target_item_id": null
        }));
    fs::write(
        &recipes_path,
        serde_json::to_string_pretty(&recipes_doc).unwrap(),
    )
    .unwrap();

    let loot_path = backend_dir.join("loot_tables/loot_tables.json");
    let mut loot_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&loot_path).unwrap()).unwrap();
    loot_doc["loot_tables"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "serra_boar_loot",
            "mode": "WeightedSingle",
            "rolls": 1,
            "guaranteed": [
                { "item_id": "animal_bone", "weight": 100, "min_qty": 1, "max_qty": 1 }
            ],
            "entries": [
                { "item_id": "toxodon_hide", "weight": 80, "min_qty": 1, "max_qty": 2 },
                { "item_id": "rare_fossil", "weight": 20, "min_qty": 1, "max_qty": 1 }
            ]
        }));
    fs::write(&loot_path, serde_json::to_string_pretty(&loot_doc).unwrap()).unwrap();

    let creatures_path = backend_dir.join("creatures/creatures.json");
    let mut creatures_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&creatures_path).unwrap()).unwrap();
    creatures_doc["creatures"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "serra_boar",
            "name": "Serra Wild Boar",
            "region_id": "serra-dourada",
            "spawn_group": "serra_ridge_pack",
            "max_hp": 95,
            "attack": 12,
            "defense": 5,
            "xp_reward": 45,
            "token_reward": 15,
            "loot_table_id": "serra_boar_loot",
            "is_mini_boss": false,
            "respawn_seconds": 25,
            "visual_asset_id": "capybara"
        }));
    fs::write(
        &creatures_path,
        serde_json::to_string_pretty(&creatures_doc).unwrap(),
    )
    .unwrap();

    refresh_backend_manifest(backend_dir, 2);
}
