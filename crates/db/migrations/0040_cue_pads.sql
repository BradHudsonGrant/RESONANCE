-- Which pad a hot cue is on, from 1 to 8. Hot cues from before pads had numbers keep NULL and
-- are shown on a free pad when their track is loaded.
ALTER TABLE cue ADD COLUMN pad INTEGER
    CHECK (pad IS NULL OR (kind = 'hot' AND pad BETWEEN 1 AND 8));

CREATE UNIQUE INDEX cue_pad ON cue (track_id, pad) WHERE pad IS NOT NULL;
