-- Ready, the one status a track has, kept per file so the table can sort and filter on it. The
-- rule is `resonance_core::ready`. `ready` is the status' rank, worst first, and `tag_stage` the
-- rank of the look-up stage it came from.
ALTER TABLE asset ADD COLUMN ready INTEGER NOT NULL DEFAULT 0 CHECK (ready BETWEEN 0 AND 6);
ALTER TABLE asset ADD COLUMN tag_stage INTEGER NOT NULL DEFAULT 0 CHECK (tag_stage BETWEEN 0 AND 3);

-- Holds everything a sort by Ready and Prep's stages read.
CREATE INDEX asset_included_ready ON asset (ready, id, track_id, tag_stage) WHERE included = 1;

-- Tracks whose status may have changed. The triggers below fill it whenever something Ready is
-- decided from changes, and the next read works those tracks out again. A track can be in it
-- twice: a unique key would take the conflict rule of the statement that fired the trigger.
CREATE TABLE ready_stale (track_id INTEGER NOT NULL) STRICT;

INSERT INTO ready_stale (track_id) SELECT id FROM track;

CREATE TRIGGER ready_asset_insert AFTER INSERT ON asset BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
    INSERT INTO ready_stale (track_id)
    SELECT track_id FROM asset WHERE audio_hash = NEW.audio_hash AND id <> NEW.id;
END;

CREATE TRIGGER ready_asset_update
AFTER UPDATE OF track_id, audio_hash, included, missing_since, title_tagged, sort_artist,
    tag_genre, tag_label, tag_year ON asset
WHEN OLD.track_id IS NOT NEW.track_id
    OR OLD.audio_hash IS NOT NEW.audio_hash
    OR OLD.included IS NOT NEW.included
    OR OLD.missing_since IS NOT NEW.missing_since
    OR OLD.title_tagged IS NOT NEW.title_tagged
    OR OLD.sort_artist IS NOT NEW.sort_artist
    OR OLD.tag_genre IS NOT NEW.tag_genre
    OR OLD.tag_label IS NOT NEW.tag_label
    OR OLD.tag_year IS NOT NEW.tag_year
BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
    INSERT INTO ready_stale (track_id)
    SELECT OLD.track_id WHERE OLD.track_id IS NOT NEW.track_id;
    -- The other files of the recording are duplicates, or stop being ones.
    INSERT INTO ready_stale (track_id)
    SELECT track_id FROM asset
    WHERE audio_hash IN (OLD.audio_hash, NEW.audio_hash) AND id <> NEW.id
        AND (OLD.audio_hash IS NOT NEW.audio_hash
            OR OLD.included IS NOT NEW.included
            OR OLD.missing_since IS NOT NEW.missing_since);
END;

CREATE TRIGGER ready_asset_delete AFTER DELETE ON asset BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id);
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE audio_hash = OLD.audio_hash;
END;

CREATE TRIGGER ready_quality_insert AFTER INSERT ON quality_flag BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE id = NEW.asset_id;
END;
CREATE TRIGGER ready_quality_delete AFTER DELETE ON quality_flag BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE id = OLD.asset_id;
END;

CREATE TRIGGER ready_proposed_tag_insert AFTER INSERT ON proposed_tag BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
END;
CREATE TRIGGER ready_proposed_tag_update AFTER UPDATE ON proposed_tag
WHEN OLD.status <> NEW.status OR OLD.track_id <> NEW.track_id BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id), (NEW.track_id);
END;
CREATE TRIGGER ready_proposed_tag_delete AFTER DELETE ON proposed_tag BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id);
END;

CREATE TRIGGER ready_proposed_artwork_insert AFTER INSERT ON proposed_artwork BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
END;
CREATE TRIGGER ready_proposed_artwork_update AFTER UPDATE ON proposed_artwork
WHEN OLD.status <> NEW.status OR OLD.track_id <> NEW.track_id BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id), (NEW.track_id);
END;
CREATE TRIGGER ready_proposed_artwork_delete AFTER DELETE ON proposed_artwork BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id);
END;

-- A value of the user's own settles the suggestion for its field.
CREATE TRIGGER ready_user_tag_insert AFTER INSERT ON user_tag BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
END;
CREATE TRIGGER ready_user_tag_update AFTER UPDATE OF track_id, field ON user_tag
WHEN OLD.track_id <> NEW.track_id OR OLD.field <> NEW.field BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id), (NEW.track_id);
END;
CREATE TRIGGER ready_user_tag_delete AFTER DELETE ON user_tag BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id);
END;

CREATE TRIGGER ready_identification_insert AFTER INSERT ON track_identification BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
END;
CREATE TRIGGER ready_identification_update AFTER UPDATE ON track_identification BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id), (NEW.track_id);
END;
CREATE TRIGGER ready_identification_delete AFTER DELETE ON track_identification BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id);
END;

CREATE TRIGGER ready_analysis_run_insert AFTER INSERT ON analysis_run
WHEN NEW.analyser = 'phrases' BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE audio_hash = NEW.audio_hash;
END;
CREATE TRIGGER ready_analysis_run_delete AFTER DELETE ON analysis_run
WHEN OLD.analyser = 'phrases' BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE audio_hash = OLD.audio_hash;
END;

CREATE TRIGGER ready_grid_auto_insert AFTER INSERT ON beat_grid_auto BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE audio_hash = NEW.audio_hash;
END;
CREATE TRIGGER ready_grid_auto_update AFTER UPDATE OF confidence ON beat_grid_auto BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE audio_hash = NEW.audio_hash;
END;
CREATE TRIGGER ready_grid_auto_delete AFTER DELETE ON beat_grid_auto BEGIN
    INSERT INTO ready_stale (track_id) SELECT track_id FROM asset WHERE audio_hash = OLD.audio_hash;
END;

CREATE TRIGGER ready_grid_user_insert AFTER INSERT ON beat_grid_user BEGIN
    INSERT INTO ready_stale (track_id) VALUES (NEW.track_id);
END;
CREATE TRIGGER ready_grid_user_delete AFTER DELETE ON beat_grid_user BEGIN
    INSERT INTO ready_stale (track_id) VALUES (OLD.track_id);
END;

-- A table the user has changed keeps its columns, and gets the one status at the end.
INSERT INTO table_column (position, column_id, width_px, chosen)
SELECT max(position) + 1, 'ready', NULL, 0 FROM table_column HAVING count(*) > 0;
