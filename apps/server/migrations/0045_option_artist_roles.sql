CREATE TABLE option_artist_roles (
    option_id TEXT NOT NULL,
    artist_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('primary','featured','collaborator','composer','lyricist','producer','performer','director','creator','other')),
    PRIMARY KEY (option_id, artist_id, role),
    FOREIGN KEY (option_id, artist_id) REFERENCES option_artists(option_id, artist_id) ON DELETE CASCADE
);
