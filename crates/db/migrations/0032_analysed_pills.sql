-- A smart view can keep the Analysed and Unanalysed pills. SQLite cannot change a CHECK in place,
-- so the table is made again with its rows.
CREATE TABLE smart_view_new (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(name)) > 0),
    position INTEGER NOT NULL,
    search TEXT,
    pill TEXT CHECK (pill IS NULL OR pill IN ('favourites', 'recent', 'analysed', 'unanalysed')),
    terms TEXT NOT NULL,
    created_ns INTEGER NOT NULL
) STRICT;

INSERT INTO smart_view_new (id, name, position, search, pill, terms, created_ns)
SELECT id, name, position, search, pill, terms, created_ns FROM smart_view;

DROP TABLE smart_view;
ALTER TABLE smart_view_new RENAME TO smart_view;
