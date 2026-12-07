-- Stable external identities are independent of version-local option row IDs.
CREATE TABLE import_event_keys (
    external_key TEXT PRIMARY KEY NOT NULL,
    event_id TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE
);
CREATE TABLE import_artist_keys (
    external_key TEXT PRIMARY KEY NOT NULL,
    artist_id TEXT NOT NULL REFERENCES artists(id) ON DELETE RESTRICT
);
CREATE TABLE import_category_keys (
    event_id TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    external_key TEXT NOT NULL,
    item_key TEXT NOT NULL,
    PRIMARY KEY (event_id, external_key),
    UNIQUE (event_id, item_key)
);
CREATE TABLE import_option_keys (
    event_id TEXT NOT NULL,
    category_key TEXT NOT NULL,
    external_key TEXT NOT NULL,
    option_key TEXT NOT NULL,
    PRIMARY KEY (event_id, category_key, external_key),
    UNIQUE (event_id, category_key, option_key),
    FOREIGN KEY (event_id, category_key) REFERENCES import_category_keys(event_id, external_key) ON DELETE CASCADE
);
CREATE TABLE import_plans (
    id TEXT PRIMARY KEY NOT NULL,
    actor_user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    payload_json TEXT NOT NULL,
    decisions_json TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('merge','create_only','sync')),
    target_event_id TEXT REFERENCES events(id) ON DELETE CASCADE,
    event_key TEXT NOT NULL,
    target_slug TEXT NOT NULL,
    state_token TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    expires_at TEXT NOT NULL,
    consumed_at TEXT,
    report_json TEXT
);
CREATE INDEX import_plans_expiry ON import_plans(expires_at);
