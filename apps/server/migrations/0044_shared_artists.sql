-- Artist identities are portable and independent of their display names.
CREATE TABLE artists (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    external_reference TEXT,
    image_url TEXT,
    image_asset_id TEXT REFERENCES assets(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TRIGGER artists_id_immutable
BEFORE UPDATE OF id ON artists
WHEN NEW.id != OLD.id
BEGIN
    SELECT RAISE(ABORT, 'artist identity is immutable');
END;

-- The association belongs to a versioned option, not to the global artist.
CREATE TABLE option_artists (
    option_id TEXT NOT NULL REFERENCES custom_question_options(id) ON DELETE CASCADE,
    artist_id TEXT NOT NULL REFERENCES artists(id) ON DELETE RESTRICT,
    sort_order INTEGER NOT NULL CHECK (sort_order >= 0),
    PRIMARY KEY (option_id, artist_id),
    UNIQUE (option_id, sort_order)
);

CREATE INDEX idx_option_artists_artist ON option_artists(artist_id);
CREATE INDEX idx_artists_image_asset ON artists(image_asset_id);
