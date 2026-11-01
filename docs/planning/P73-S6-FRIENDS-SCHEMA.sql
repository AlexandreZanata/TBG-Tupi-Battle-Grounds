-- P73 S6 conceptual additive schema, NOT an installed migration.
-- Run only on disposable fixtures during planning. Allocate the next free
-- version after the integrated history schema; do not rewrite applied work.
-- Pending-request expiry does not authorize deleting history/accepted friends.

ALTER TABLE accounts ADD COLUMN friend_requests_enabled INTEGER NOT NULL DEFAULT 1
  CHECK (friend_requests_enabled IN (0, 1));
ALTER TABLE accounts ADD COLUMN friend_revision INTEGER NOT NULL DEFAULT 0
  CHECK (friend_revision >= 0);

CREATE TABLE player_friend_relationships (
  low_account_id INTEGER NOT NULL REFERENCES accounts(id),
  high_account_id INTEGER NOT NULL REFERENCES accounts(id),
  state TEXT NOT NULL CHECK (state IN ('pending', 'accepted')),
  request_id BLOB NOT NULL UNIQUE CHECK (length(request_id) = 16),
  requested_by INTEGER NOT NULL REFERENCES accounts(id),
  created_unix INTEGER NOT NULL CHECK (created_unix >= 0),
  updated_unix INTEGER NOT NULL CHECK (updated_unix >= created_unix),
  expires_unix INTEGER,
  revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0),
  PRIMARY KEY (low_account_id, high_account_id),
  CHECK (low_account_id < high_account_id),
  CHECK (requested_by IN (low_account_id, high_account_id)),
  CHECK ((state = 'pending' AND expires_unix IS NOT NULL AND expires_unix > created_unix)
      OR (state = 'accepted' AND expires_unix IS NULL))
);
CREATE INDEX player_friends_by_low
  ON player_friend_relationships(low_account_id, state, updated_unix DESC);
CREATE INDEX player_friends_by_high
  ON player_friend_relationships(high_account_id, state, updated_unix DESC);
CREATE INDEX player_friend_pending_expiry
  ON player_friend_relationships(expires_unix) WHERE state = 'pending';

-- Mutations must authorize the actor and state in the same transaction.
-- Send/retry/crossed-send must converge on this one canonical pair.
-- Acceptance checks recipient role, expiry, revision and both friend caps,
-- sets expires_unix=NULL, then increments both accounts' friend_revision.
-- Cancel/Decline operates only on pending; Remove is an explicit accepted
-- relationship action. Use conditional state checks, never an unconditional
-- delete from an old pending-view action. Caps are application invariants.
-- API projections omit internal account IDs and the other user's graph.
