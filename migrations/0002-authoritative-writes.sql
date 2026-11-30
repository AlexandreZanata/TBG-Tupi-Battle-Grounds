-- C015/C017 location ownership changes and immutable transfer outcomes.
GRANT UPDATE (region_id) ON tbg_origins.character_locations TO tbg_origins_runtime;
GRANT SELECT ON tbg_origins.transfer_receipts TO tbg_origins_runtime;
GRANT INSERT (
    world_id, character_id, transfer_id, source_region_id, destination_region_id,
    destination_x_cm, destination_z_cm, expected_revision, request_digest,
    disposition, result_region_id, result_x_cm, result_z_cm, result_revision
) ON tbg_origins.transfer_receipts TO tbg_origins_runtime;

-- C015/C016 conditional wallet updates and immutable reward outcomes.
GRANT SELECT ON tbg_origins.character_balances TO tbg_origins_runtime;
GRANT UPDATE (balance, economy_revision) ON tbg_origins.character_balances TO tbg_origins_runtime;
GRANT SELECT ON tbg_origins.reward_receipts TO tbg_origins_runtime;
GRANT INSERT (
    world_id, region_run_id, spawn_ordinal, format_version, origin_region_id,
    catalog_digest, character_id, reward_content_id, currency_key, delta,
    request_digest, previous_balance, result_balance, previous_revision, result_revision
) ON tbg_origins.reward_receipts TO tbg_origins_runtime;
