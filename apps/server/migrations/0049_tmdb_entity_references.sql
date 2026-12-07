-- A entity can retain its existing generic external_reference while also
-- recording the TMDB resource and its namespace (movie, tv, person).
CREATE TABLE catalog_entity_tmdb_refs (
    entity_id TEXT PRIMARY KEY NOT NULL REFERENCES catalog_entities(id) ON DELETE CASCADE,
    resource_type TEXT NOT NULL CHECK (resource_type IN ('movie','tv','person')),
    resource_id INTEGER NOT NULL CHECK (resource_id > 0),
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(resource_type, resource_id)
);
