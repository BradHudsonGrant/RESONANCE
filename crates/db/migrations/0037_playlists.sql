-- Playlists in place of collections and smart views. A playlist holds tracks in order, follows
-- another app's library, or holds filters: `terms` is NULL for the first two. Names are unique
-- through an index, so a later migration can change the rule without making the table again.
CREATE TABLE playlist (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE CHECK (length(trim(name)) > 0),
    position INTEGER NOT NULL,
    created_ns INTEGER NOT NULL,
    external_library_id INTEGER REFERENCES external_library (id) ON DELETE CASCADE,
    search TEXT,
    pill TEXT CHECK (pill IS NULL OR pill IN ('favourites', 'recent', 'analysed', 'unanalysed')),
    terms TEXT,
    CHECK (terms IS NULL OR external_library_id IS NULL),
    CHECK (terms IS NOT NULL OR (search IS NULL AND pill IS NULL))
) STRICT;

CREATE TABLE playlist_item (
    playlist_id INTEGER NOT NULL REFERENCES playlist (id) ON DELETE CASCADE,
    track_id INTEGER NOT NULL REFERENCES track (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    added_ns INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, track_id)
) STRICT;

-- A collection keeps its id, which the undo steps of a kept copy name. The order is the one the
-- sidebar had: collections, then the ones that follow a playlist file. Smart views come last and
-- are added in `crates/db/src/playlists.rs`, since a name can be taken by a collection.
INSERT INTO playlist (id, name, position, created_ns, external_library_id)
SELECT id, name,
       row_number() OVER (ORDER BY external_library_id IS NOT NULL, position, id) - 1,
       created_ns, external_library_id
FROM collection;

INSERT INTO playlist_item (playlist_id, track_id, position, added_ns)
SELECT collection_id, track_id, position, added_ns FROM collection_item;

DROP TABLE collection_item;
DROP TABLE collection;

CREATE UNIQUE INDEX playlist_name ON playlist (name);
CREATE UNIQUE INDEX playlist_external_library ON playlist (external_library_id)
    WHERE external_library_id IS NOT NULL;
CREATE INDEX playlist_item_order ON playlist_item (playlist_id, position, track_id);
CREATE INDEX playlist_item_track ON playlist_item (track_id);

-- Library and playlists each keep a sort, so a playlist opens in its own order however Library is
-- sorted.
CREATE TABLE table_sort_new (
    list TEXT NOT NULL CHECK (list IN ('library', 'playlist')),
    position INTEGER NOT NULL,
    column_id TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('asc', 'desc')),
    PRIMARY KEY (list, position)
) STRICT;

INSERT INTO table_sort_new (list, position, column_id, direction)
SELECT 'library', position, column_id, direction FROM table_sort;

DROP TABLE table_sort;
ALTER TABLE table_sort_new RENAME TO table_sort;
