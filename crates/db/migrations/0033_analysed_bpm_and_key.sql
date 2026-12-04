-- The analysed BPM and key of an asset's track, shown, sorted and filtered on where its tags
-- have none. The BPM follows the user's corrected grid over the automatic one, in track time.
ALTER TABLE asset ADD COLUMN analysed_bpm REAL;
ALTER TABLE asset ADD COLUMN analysed_key TEXT;
ALTER TABLE asset ADD COLUMN analysed_sort_key TEXT;

UPDATE asset
SET analysed_bpm = COALESCE(
        (SELECT bpm FROM beat_grid_user WHERE beat_grid_user.track_id = asset.track_id),
        (SELECT beat_grid_auto.bpm / asset.tempo_ratio FROM beat_grid_auto
         WHERE beat_grid_auto.audio_hash = asset.audio_hash)
    ),
    analysed_key = (SELECT key FROM key_auto WHERE key_auto.audio_hash = asset.audio_hash),
    analysed_sort_key = (
        SELECT CASE
            WHEN length(key) = 2 THEN '0' || key
            ELSE key
        END
        FROM key_auto WHERE key_auto.audio_hash = asset.audio_hash
    )
WHERE audio_hash IS NOT NULL;

DROP INDEX asset_included_bpm_asc;
DROP INDEX asset_included_bpm_desc;
DROP INDEX asset_included_sort_key_asc;
DROP INDEX asset_included_sort_key_desc;
DROP INDEX asset_included_bpm;
DROP INDEX asset_included_key;
DROP INDEX asset_missing_bpm;
DROP INDEX asset_missing_key;

CREATE INDEX asset_included_bpm_asc ON asset (
    (COALESCE(tag_bpm, analysed_bpm) IS NULL) ASC, COALESCE(tag_bpm, analysed_bpm) ASC, id ASC
) WHERE included = 1;
CREATE INDEX asset_included_bpm_desc ON asset (
    (COALESCE(tag_bpm, analysed_bpm) IS NULL) ASC, COALESCE(tag_bpm, analysed_bpm) DESC, id DESC
) WHERE included = 1;
CREATE INDEX asset_included_sort_key_asc ON asset (
    (COALESCE(sort_key, analysed_sort_key) IS NULL) ASC,
    COALESCE(sort_key, analysed_sort_key) ASC,
    id ASC
) WHERE included = 1;
CREATE INDEX asset_included_sort_key_desc ON asset (
    (COALESCE(sort_key, analysed_sort_key) IS NULL) ASC,
    COALESCE(sort_key, analysed_sort_key) DESC,
    id DESC
) WHERE included = 1;
CREATE INDEX asset_included_bpm ON asset (COALESCE(tag_bpm, analysed_bpm)) WHERE included = 1;
CREATE INDEX asset_included_key ON asset (COALESCE(tag_key, analysed_key)) WHERE included = 1;
CREATE INDEX asset_missing_bpm ON asset (id)
    WHERE included = 1 AND tag_bpm IS NULL AND analysed_bpm IS NULL;
CREATE INDEX asset_missing_key ON asset (id)
    WHERE included = 1 AND tag_key IS NULL AND analysed_key IS NULL;
