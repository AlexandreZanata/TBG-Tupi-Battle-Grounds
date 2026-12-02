-- Pending email proofs retain the selected appearance until the first character is created.
ALTER TABLE tbg_origins.preview_pending ADD COLUMN appearance_id text NOT NULL DEFAULT 'human_base'
    CHECK (appearance_id ~ '^[a-z][a-z0-9_]{0,63}$');
