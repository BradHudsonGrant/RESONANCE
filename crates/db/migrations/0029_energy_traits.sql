-- The energy row gains the track's scalar summary: its energy, the four other traits the
-- inspector shows and the mastering crest factor. Nothing has written energy rows yet, so the
-- table is made again rather than altered.
DROP TABLE energy_auto;

-- `curve` holds one energy byte per bar. Traits run from 0 to 1. The crest factors are peak to
-- RMS in decibels under 150 Hz and from 400 Hz to 4 kHz.
CREATE TABLE energy_auto (
    audio_hash BLOB PRIMARY KEY CHECK (length(audio_hash) = 32),
    curve BLOB NOT NULL,
    energy REAL NOT NULL CHECK (energy >= 0.0 AND energy <= 1.0),
    danceability REAL NOT NULL CHECK (danceability >= 0.0 AND danceability <= 1.0),
    warmth REAL NOT NULL CHECK (warmth >= 0.0 AND warmth <= 1.0),
    vocal_presence REAL NOT NULL CHECK (vocal_presence >= 0.0 AND vocal_presence <= 1.0),
    groove REAL NOT NULL CHECK (groove >= 0.0 AND groove <= 1.0),
    crest_low_db REAL NOT NULL CHECK (crest_low_db >= 0.0),
    crest_mid_db REAL NOT NULL CHECK (crest_mid_db >= 0.0),
    confidence REAL NOT NULL CHECK (confidence >= 0.0 AND confidence <= 1.0)
) STRICT;
