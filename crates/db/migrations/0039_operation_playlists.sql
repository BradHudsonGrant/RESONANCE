-- The playlists an edit changed, as they were before it (`after` 0) and after it (`after` 1), so
-- the edit can be undone. A NULL name means the playlist was not there on that side. `tracks`
-- says whether its tracks were recorded on that side.
CREATE TABLE operation_playlist (
    operation_id INTEGER NOT NULL REFERENCES operation (id) ON DELETE CASCADE,
    playlist_id INTEGER NOT NULL,
    after INTEGER NOT NULL CHECK (after IN (0, 1)),
    name TEXT,
    parent_id INTEGER,
    position INTEGER,
    folder INTEGER CHECK (folder IN (0, 1)),
    created_ns INTEGER,
    search TEXT,
    pill TEXT,
    terms TEXT,
    tracks INTEGER NOT NULL CHECK (tracks IN (0, 1)),
    PRIMARY KEY (operation_id, playlist_id, after)
) STRICT;

CREATE TABLE operation_playlist_item (
    operation_id INTEGER NOT NULL,
    playlist_id INTEGER NOT NULL,
    after INTEGER NOT NULL,
    track_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    added_ns INTEGER NOT NULL,
    PRIMARY KEY (operation_id, playlist_id, after, track_id),
    FOREIGN KEY (operation_id, playlist_id, after)
        REFERENCES operation_playlist (operation_id, playlist_id, after) ON DELETE CASCADE
) STRICT;
