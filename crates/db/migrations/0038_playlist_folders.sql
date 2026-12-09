-- Folders are rows of `playlist` with `folder` set, so playlists and folders share one order inside
-- the folder that holds them, as in rekordbox. A folder holds no tracks and no filters. Deleting a
-- folder moves what it holds up first, so the reference has no action of its own.
ALTER TABLE playlist ADD COLUMN parent_id INTEGER REFERENCES playlist (id);
ALTER TABLE playlist ADD COLUMN folder INTEGER NOT NULL DEFAULT 0 CHECK (folder IN (0, 1));
-- Folders start closed, and stay as the user left them.
ALTER TABLE playlist ADD COLUMN open INTEGER NOT NULL DEFAULT 0 CHECK (open IN (0, 1));

-- A name only has to be free inside its folder.
DROP INDEX playlist_name;
CREATE UNIQUE INDEX playlist_name ON playlist (ifnull(parent_id, 0), name);
CREATE INDEX playlist_parent ON playlist (parent_id, position);
