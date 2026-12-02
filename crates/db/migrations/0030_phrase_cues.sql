-- A proposed loop needs an end, and phrase detection records how a recording starts and ends.
-- Nothing has written proposed cues yet, so the table is made again rather than altered.
DROP TABLE cue_proposed;

-- Cues analysis proposes, in the time of the decoded audio. Accepting one copies it into the
-- user's `cue` table in track time, so a new analysis that replaces these rows never moves or
-- deletes it. `end_s` is set for a loop and only for a loop.
CREATE TABLE cue_proposed (
    id INTEGER PRIMARY KEY,
    audio_hash BLOB NOT NULL CHECK (length(audio_hash) = 32),
    kind TEXT NOT NULL CHECK (
        kind IN ('mix_in', 'groove_in', 'breakdown', 'buildup', 'drop', 'mix_out', 'loop')
    ),
    position_s REAL NOT NULL CHECK (position_s >= 0.0),
    end_s REAL CHECK ((kind = 'loop') = (end_s IS NOT NULL) AND (end_s IS NULL OR end_s > position_s)),
    confidence REAL NOT NULL CHECK (confidence >= 0.0 AND confidence <= 1.0)
) STRICT;

CREATE INDEX cue_proposed_audio ON cue_proposed (audio_hash, position_s);

CREATE TABLE phrase_edges_auto (
    audio_hash BLOB PRIMARY KEY CHECK (length(audio_hash) = 32),
    cold_vocal_intro INTEGER NOT NULL CHECK (cold_vocal_intro IN (0, 1)),
    beatless_intro INTEGER NOT NULL CHECK (beatless_intro IN (0, 1)),
    beatless_outro INTEGER NOT NULL CHECK (beatless_outro IN (0, 1)),
    sustained_bass_outro INTEGER NOT NULL CHECK (sustained_bass_outro IN (0, 1))
) STRICT;
