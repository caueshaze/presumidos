-- Catalog entities unify people, groups, works, teams and specials under immutable UUIDs.
CREATE TABLE catalog_entities (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    kind TEXT NOT NULL DEFAULT 'person' CHECK (kind IN ('person','group','movie','series','album','song','music_video','team','podcast','special')),
    external_reference TEXT,
    image_url TEXT,
    image_asset_id TEXT REFERENCES assets(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TRIGGER catalog_entities_id_immutable
BEFORE UPDATE OF id ON catalog_entities
WHEN NEW.id != OLD.id
BEGIN
    SELECT RAISE(ABORT, 'entity identity is immutable');
END;

INSERT INTO catalog_entities (id, name, kind, external_reference, image_url, image_asset_id, created_at, updated_at)
SELECT id, name, 'person', external_reference, image_url, image_asset_id, created_at, updated_at
FROM artists;

CREATE INDEX idx_catalog_entities_kind ON catalog_entities(kind);
CREATE INDEX idx_catalog_entities_image_asset ON catalog_entities(image_asset_id);

CREATE TABLE option_entities (
    option_id TEXT NOT NULL REFERENCES custom_question_options(id) ON DELETE CASCADE,
    entity_id TEXT NOT NULL REFERENCES catalog_entities(id) ON DELETE RESTRICT,
    sort_order INTEGER NOT NULL CHECK (sort_order >= 0),
    PRIMARY KEY (option_id, entity_id),
    UNIQUE (option_id, sort_order)
);

INSERT INTO option_entities (option_id, entity_id, sort_order)
SELECT option_id, artist_id, sort_order
FROM option_artists;

CREATE INDEX idx_option_entities_entity ON option_entities(entity_id);

CREATE TABLE option_entity_roles (
    option_id TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('primary','featured','collaborator','composer','lyricist','producer','performer','director','creator','work','actor','writer','other')),
    PRIMARY KEY (option_id, entity_id, role),
    FOREIGN KEY (option_id, entity_id) REFERENCES option_entities(option_id, entity_id) ON DELETE CASCADE
);

INSERT INTO option_entity_roles (option_id, entity_id, role)
SELECT option_id, artist_id, role
FROM option_artist_roles;

ALTER TABLE custom_question_options
    ADD COLUMN visual_entity_id TEXT REFERENCES catalog_entities(id) ON DELETE RESTRICT;

CREATE INDEX idx_custom_question_options_visual_entity
    ON custom_question_options(visual_entity_id);

ALTER TABLE prediction_items
    ADD COLUMN category_group TEXT;

CREATE TABLE import_entity_keys (
    external_key TEXT PRIMARY KEY NOT NULL,
    entity_id TEXT NOT NULL REFERENCES catalog_entities(id) ON DELETE RESTRICT
);

INSERT INTO import_entity_keys (external_key, entity_id)
SELECT external_key, artist_id
FROM import_artist_keys;

DROP TABLE option_artist_roles;
DROP TABLE option_artists;
DROP TABLE import_artist_keys;
DROP TRIGGER IF EXISTS artists_id_immutable;
DROP TABLE artists;
