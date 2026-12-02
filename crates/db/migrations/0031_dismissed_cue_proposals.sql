-- Proposed cues the user turned down, in track time. Proposals are replaced whenever a recording
-- is analysed again, so a dismissal is kept by position on the track rather than by proposal id,
-- and a new analysis that proposes the same spot leaves it dismissed.
CREATE TABLE cue_proposal_dismissed (
    track_id INTEGER NOT NULL REFERENCES track (id) ON DELETE CASCADE,
    position_s REAL NOT NULL CHECK (position_s >= 0.0),
    PRIMARY KEY (track_id, position_s)
) STRICT, WITHOUT ROWID;
