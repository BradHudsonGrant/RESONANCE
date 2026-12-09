use resonance_core::analysis::{
    AnalysisKey, AnalysisProvenance, AnalysisRun, AnalysisStatus, BeatGrid, KeyReading,
    decode_beats, encode_beats,
};
use resonance_core::analysis_tags::AnalysedValues;
use resonance_core::bar_summary::{
    AudioTraits, BarSummary, EnergyProfile, MasteringCrest, decode_bars, encode_bars,
};
use resonance_core::identity::{AssetAlignment, ContentHash};
use resonance_core::key::Key;
use rusqlite::{OptionalExtension, params};

use crate::{Database, DbError};

/// Whether the listed file's recording has been through every analyser. Phrases run last, so a
/// run of theirs, done or failed, at any version, means the whole pass reached the recording.
/// Spelled out because `concat!` takes only literals; a test holds it to
/// [`resonance_core::phrase::ANALYSER_NAME`].
macro_rules! analysed_sql {
    () => {
        "EXISTS (SELECT 1 FROM analysis_run
             WHERE analysis_run.audio_hash = asset.audio_hash
               AND analysis_run.analyser = 'phrases')"
    };
}

/// Whether the user has checked the track's grid in the editor.
macro_rules! grid_checked_sql {
    () => {
        "EXISTS (SELECT 1 FROM beat_grid_user WHERE beat_grid_user.track_id = asset.track_id)"
    };
}

macro_rules! auto_grid_confidence_sql {
    () => {
        "(SELECT confidence FROM beat_grid_auto WHERE beat_grid_auto.audio_hash = asset.audio_hash)"
    };
}

/// A listed track's analysis columns: whether it is analysed, its energy, its analysed BPM and
/// key, whether its grid is checked and how sure the analyser was of it.
macro_rules! analysis_columns_sql {
    () => {
        concat!(
            $crate::analysis::analysed_sql!(),
            ", (SELECT energy FROM energy_auto WHERE energy_auto.audio_hash = asset.audio_hash)",
            ", asset.analysed_bpm, asset.analysed_key, ",
            $crate::analysis::grid_checked_sql!(),
            ", ",
            $crate::analysis::auto_grid_confidence_sql!()
        )
    };
}
pub(crate) use {analysed_sql, analysis_columns_sql, auto_grid_confidence_sql, grid_checked_sql};

/// How sure the track's grid is, from 0 to 1. A grid the user checked counts as sure.
pub(crate) const GRID_CONFIDENCE_SQL: &str = concat!(
    "(CASE WHEN ",
    grid_checked_sql!(),
    " THEN 1.0 ELSE ",
    auto_grid_confidence_sql!(),
    " END)"
);

/// Analysed tracks whose grid the analyser is unsure of and the user hasn't checked, as Ready's
/// Check the grid has it. `{below}` is the confidence under which a grid needs a check.
pub(crate) fn needs_grid_check_sql(below: &str) -> String {
    format!(
        "({ANALYSED_SQL} AND NOT {checked} AND COALESCE({auto}, 0) < {below})",
        checked = grid_checked_sql!(),
        auto = auto_grid_confidence_sql!(),
    )
}

pub(crate) const ANALYSED_SQL: &str = analysed_sql!();

/// Sets the analysed BPM and key columns of the assets the condition picks: the user's grid of
/// the track over the automatic grid of the file, moved into track time, and the estimated key.
/// The sort key pads the Camelot hour to two digits, as `Key::sort_code` does.
const REFRESH_ANALYSED_SQL: &str = "UPDATE asset
     SET analysed_bpm = COALESCE(
             (SELECT bpm FROM beat_grid_user WHERE beat_grid_user.track_id = asset.track_id),
             (SELECT beat_grid_auto.bpm / asset.tempo_ratio FROM beat_grid_auto
              WHERE beat_grid_auto.audio_hash = asset.audio_hash)
         ),
         analysed_key = (SELECT key FROM key_auto WHERE key_auto.audio_hash = asset.audio_hash),
         analysed_sort_key = (
             SELECT CASE WHEN length(key) = 2 THEN '0' || key ELSE key END
             FROM key_auto WHERE key_auto.audio_hash = asset.audio_hash
         )";

/// The grid a track shows, in track time, and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveBeatGrid {
    pub grid: BeatGrid,
    pub provenance: AnalysisProvenance,
}

/// A track's primary file, ready to be decoded for analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalysisCandidate {
    pub track_id: i64,
    pub audio_hash: ContentHash,
    pub source_folder: String,
    pub path: String,
    /// When the track came into the library.
    pub added_ns: i64,
}

impl Database {
    /// The primary file of every track that has an audio hash and is on disk, or of only
    /// `track_ids` when given, in track order. Tracks that share a recording each appear, so the
    /// caller decodes a recording once and skips it the second time.
    pub fn analysis_candidates(
        &self,
        track_ids: Option<&[i64]>,
    ) -> Result<Vec<AnalysisCandidate>, DbError> {
        const SELECT: &str = "SELECT asset.track_id, asset.audio_hash, source.folder, asset.path,
                 track.added_ns
             FROM asset
             JOIN source ON source.id = asset.source_id
             JOIN track ON track.id = asset.track_id
             WHERE asset.is_primary = 1 AND asset.included = 1
               AND asset.missing_since IS NULL AND asset.audio_hash IS NOT NULL";
        let read = |row: &rusqlite::Row<'_>| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Vec<u8>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        };
        let mut rows = Vec::new();
        match track_ids {
            None => {
                let mut statement = self
                    .connection
                    .prepare(&format!("{SELECT} ORDER BY asset.track_id"))?;
                rows = statement.query_map([], read)?.collect::<Result<_, _>>()?;
            }
            Some(ids) => {
                for chunk in ids.chunks(500) {
                    let placeholders = vec!["?"; chunk.len()].join(", ");
                    let mut statement = self.connection.prepare(&format!(
                        "{SELECT} AND asset.track_id IN ({placeholders}) ORDER BY asset.track_id"
                    ))?;
                    let found: Vec<_> = statement
                        .query_map(rusqlite::params_from_iter(chunk), read)?
                        .collect::<Result<_, _>>()?;
                    rows.extend(found);
                }
            }
        }
        rows.into_iter()
            .map(|(track_id, hash, source_folder, path, added_ns)| {
                let bytes: [u8; 32] =
                    hash.try_into()
                        .map_err(|bytes: Vec<u8>| DbError::UnknownName {
                            column: "asset.audio_hash",
                            name: format!("{} bytes", bytes.len()),
                        })?;
                Ok(AnalysisCandidate {
                    track_id,
                    audio_hash: ContentHash::from_bytes(bytes),
                    source_folder,
                    path,
                    added_ns,
                })
            })
            .collect()
    }

    /// The audio hash of a track's primary file, once it has one.
    pub fn primary_audio_hash(&self, track_id: i64) -> Result<Option<ContentHash>, DbError> {
        let hash = self
            .connection
            .query_row(
                "SELECT audio_hash FROM asset
                 WHERE track_id = ?1 AND is_primary = 1 AND included = 1
                   AND audio_hash IS NOT NULL",
                [track_id],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        Ok(hash
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .map(ContentHash::from_bytes))
    }

    /// The run cached for this recording under `key`, if any.
    pub fn analysis_run(
        &self,
        audio_hash: &ContentHash,
        key: &AnalysisKey,
    ) -> Result<Option<AnalysisRun>, DbError> {
        let found = self
            .connection
            .query_row(
                "SELECT status, confidence, completed_ns FROM analysis_run
                 WHERE audio_hash = ?1 AND analyser = ?2 AND version = ?3 AND param_hash = ?4",
                params![
                    audio_hash.as_bytes().as_slice(),
                    key.analyser,
                    key.version,
                    key.param_hash.as_slice()
                ],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<f64>>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((status, confidence, completed_ns)) = found else {
            return Ok(None);
        };
        let status = AnalysisStatus::from_name(&status).ok_or(DbError::UnknownName {
            column: "analysis_run.status",
            name: status,
        })?;
        Ok(Some(AnalysisRun {
            key: key.clone(),
            status,
            confidence: confidence.map(|value| value as f32),
            completed_ns,
        }))
    }

    pub fn record_analysis_run(
        &mut self,
        audio_hash: &ContentHash,
        run: &AnalysisRun,
    ) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO analysis_run
                 (audio_hash, analyser, version, param_hash, status, confidence, completed_ns)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (audio_hash, analyser, version, param_hash) DO UPDATE SET
                 status = excluded.status,
                 confidence = excluded.confidence,
                 completed_ns = excluded.completed_ns",
            params![
                audio_hash.as_bytes().as_slice(),
                run.key.analyser,
                run.key.version,
                run.key.param_hash.as_slice(),
                run.status.name(),
                run.confidence.map(f64::from),
                run.completed_ns
            ],
        )?;
        Ok(())
    }

    /// Replaces the automatic grid for a recording. A user's grid for any of its tracks stays.
    pub fn store_beat_grid_auto(
        &mut self,
        audio_hash: &ContentHash,
        grid: &BeatGrid,
        confidence: f32,
    ) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO beat_grid_auto (audio_hash, bpm, beats, first_downbeat, confidence)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (audio_hash) DO UPDATE SET
                 bpm = excluded.bpm,
                 beats = excluded.beats,
                 first_downbeat = excluded.first_downbeat,
                 confidence = excluded.confidence",
            params![
                audio_hash.as_bytes().as_slice(),
                grid.bpm,
                encode_beats(&grid.beats_s),
                grid.first_downbeat,
                f64::from(confidence)
            ],
        )?;
        self.refresh_analysed_columns_of_recording(audio_hash)
    }

    /// Replaces the estimated key of a recording.
    pub fn store_key_auto(
        &mut self,
        audio_hash: &ContentHash,
        reading: &KeyReading,
    ) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO key_auto (audio_hash, key, tuning_cents, confidence)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (audio_hash) DO UPDATE SET
                 key = excluded.key,
                 tuning_cents = excluded.tuning_cents,
                 confidence = excluded.confidence",
            params![
                audio_hash.as_bytes().as_slice(),
                reading.key.camelot(),
                f64::from(reading.tuning_cents),
                f64::from(reading.confidence)
            ],
        )?;
        self.refresh_analysed_columns_of_recording(audio_hash)
    }

    pub fn key_auto(&self, audio_hash: &ContentHash) -> Result<Option<KeyReading>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT key, tuning_cents, confidence FROM key_auto WHERE audio_hash = ?1",
                [audio_hash.as_bytes().as_slice()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, f64>(1)?,
                        row.get::<_, f64>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((code, tuning_cents, confidence)) = row else {
            return Ok(None);
        };
        let key = code.parse::<Key>().map_err(|_| DbError::UnknownName {
            column: "key_auto.key",
            name: code,
        })?;
        Ok(Some(KeyReading {
            key,
            tuning_cents: tuning_cents as f32,
            confidence: confidence as f32,
        }))
    }

    /// Replaces the bar summaries of a recording, packed 48 bytes a bar.
    pub fn store_bar_features_auto(
        &mut self,
        audio_hash: &ContentHash,
        bars: &[BarSummary],
    ) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO bar_features_auto (audio_hash, bars) VALUES (?1, ?2)
             ON CONFLICT (audio_hash) DO UPDATE SET bars = excluded.bars",
            params![audio_hash.as_bytes().as_slice(), encode_bars(bars)],
        )?;
        Ok(())
    }

    pub fn bar_features_auto(
        &self,
        audio_hash: &ContentHash,
    ) -> Result<Option<Vec<BarSummary>>, DbError> {
        let bytes = self
            .connection
            .query_row(
                "SELECT bars FROM bar_features_auto WHERE audio_hash = ?1",
                [audio_hash.as_bytes().as_slice()],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        let Some(bytes) = bytes else {
            return Ok(None);
        };
        decode_bars(&bytes)
            .map(Some)
            .ok_or_else(|| DbError::UnknownName {
                column: "bar_features_auto.bars",
                name: format!("{} bytes (expected a multiple of 48)", bytes.len()),
            })
    }

    /// Replaces the energy curve, traits and crest factor of a recording.
    pub fn store_energy_auto(
        &mut self,
        audio_hash: &ContentHash,
        profile: &EnergyProfile,
        confidence: f32,
    ) -> Result<(), DbError> {
        let traits = &profile.traits;
        self.connection.execute(
            "INSERT INTO energy_auto (
                 audio_hash, curve, energy, danceability, warmth, vocal_presence, groove,
                 crest_low_db, crest_mid_db, confidence
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (audio_hash) DO UPDATE SET
                 curve = excluded.curve,
                 energy = excluded.energy,
                 danceability = excluded.danceability,
                 warmth = excluded.warmth,
                 vocal_presence = excluded.vocal_presence,
                 groove = excluded.groove,
                 crest_low_db = excluded.crest_low_db,
                 crest_mid_db = excluded.crest_mid_db,
                 confidence = excluded.confidence",
            params![
                audio_hash.as_bytes().as_slice(),
                profile.curve,
                f64::from(traits.energy),
                f64::from(traits.danceability),
                f64::from(traits.warmth),
                f64::from(traits.vocal_presence),
                f64::from(traits.groove),
                f64::from(profile.crest.low_db),
                f64::from(profile.crest.mid_db),
                f64::from(confidence)
            ],
        )?;
        Ok(())
    }

    /// The energy profile of a recording and the confidence of the grid its bars came from.
    pub fn energy_auto(
        &self,
        audio_hash: &ContentHash,
    ) -> Result<Option<(EnergyProfile, f32)>, DbError> {
        Ok(self
            .connection
            .query_row(
                "SELECT curve, energy, danceability, warmth, vocal_presence, groove,
                        crest_low_db, crest_mid_db, confidence
                 FROM energy_auto WHERE audio_hash = ?1",
                [audio_hash.as_bytes().as_slice()],
                |row| {
                    let real = |index: usize| row.get::<_, f64>(index).map(|value| value as f32);
                    Ok((
                        EnergyProfile {
                            curve: row.get(0)?,
                            traits: AudioTraits {
                                energy: real(1)?,
                                danceability: real(2)?,
                                warmth: real(3)?,
                                vocal_presence: real(4)?,
                                groove: real(5)?,
                            },
                            crest: MasteringCrest {
                                low_db: real(6)?,
                                mid_db: real(7)?,
                            },
                        },
                        real(8)?,
                    ))
                },
            )
            .optional()?)
    }

    /// Stores the user's grid for a track, in track time.
    pub fn set_beat_grid_user(&mut self, track_id: i64, grid: &BeatGrid) -> Result<(), DbError> {
        self.connection.execute(
            "INSERT INTO beat_grid_user (track_id, bpm, beats, first_downbeat, edited_ns)
             VALUES (?1, ?2, ?3, ?4, CAST(unixepoch('subsec') * 1000000000 AS INTEGER))
             ON CONFLICT (track_id) DO UPDATE SET
                 bpm = excluded.bpm,
                 beats = excluded.beats,
                 first_downbeat = excluded.first_downbeat,
                 edited_ns = excluded.edited_ns",
            params![
                track_id,
                grid.bpm,
                encode_beats(&grid.beats_s),
                grid.first_downbeat
            ],
        )?;
        self.refresh_analysed_columns_of_track(track_id)
    }

    /// Drops the user's grid, so the track shows the automatic one again.
    pub fn clear_beat_grid_user(&mut self, track_id: i64) -> Result<(), DbError> {
        self.connection
            .execute("DELETE FROM beat_grid_user WHERE track_id = ?1", [track_id])?;
        self.refresh_analysed_columns_of_track(track_id)
    }

    fn refresh_analysed_columns_of_recording(
        &mut self,
        audio_hash: &ContentHash,
    ) -> Result<(), DbError> {
        self.connection.execute(
            &format!("{REFRESH_ANALYSED_SQL} WHERE audio_hash = ?1"),
            [audio_hash.as_bytes().as_slice()],
        )?;
        Ok(())
    }

    fn refresh_analysed_columns_of_track(&mut self, track_id: i64) -> Result<(), DbError> {
        self.connection.execute(
            &format!("{REFRESH_ANALYSED_SQL} WHERE track_id = ?1"),
            [track_id],
        )?;
        Ok(())
    }

    /// The tracks whose primary file is this recording, in track order.
    pub fn tracks_of_recording(&self, audio_hash: &ContentHash) -> Result<Vec<i64>, DbError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT DISTINCT track_id FROM asset
             WHERE audio_hash = ?1 AND is_primary = 1 AND included = 1
             ORDER BY track_id",
        )?;
        let ids = statement
            .query_map([audio_hash.as_bytes().as_slice()], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// What analysis knows about a track, for proposing its tags: the effective grid, the
    /// estimated key and the energy of its primary file's recording.
    pub fn analysed_values(&self, track_id: i64) -> Result<AnalysedValues, DbError> {
        let grid = self
            .effective_beat_grid(track_id)?
            .map(|effective| (effective.grid, effective.provenance));
        let Some(hash) = self.primary_audio_hash(track_id)? else {
            return Ok(AnalysedValues {
                grid,
                ..AnalysedValues::default()
            });
        };
        Ok(AnalysedValues {
            grid,
            key: self.key_auto(&hash)?,
            energy: self
                .energy_auto(&hash)?
                .map(|(profile, confidence)| (profile.traits.energy, confidence)),
        })
    }

    /// Every track with an analysis result, in track order.
    pub fn analysed_tracks(&self) -> Result<Vec<i64>, DbError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT DISTINCT asset.track_id FROM asset
             WHERE asset.is_primary = 1 AND asset.included = 1 AND (
                 EXISTS (SELECT 1 FROM beat_grid_user WHERE beat_grid_user.track_id = asset.track_id)
                 OR EXISTS (SELECT 1 FROM beat_grid_auto
                            WHERE beat_grid_auto.audio_hash = asset.audio_hash)
                 OR EXISTS (SELECT 1 FROM key_auto WHERE key_auto.audio_hash = asset.audio_hash)
             )
             ORDER BY asset.track_id",
        )?;
        let ids = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    /// The user's grid if there is one, else the automatic grid of the track's primary file
    /// moved into track time.
    pub fn effective_beat_grid(&self, track_id: i64) -> Result<Option<EffectiveBeatGrid>, DbError> {
        let user = self
            .connection
            .query_row(
                "SELECT bpm, beats, first_downbeat FROM beat_grid_user WHERE track_id = ?1",
                [track_id],
                |row| {
                    Ok((
                        row.get::<_, f64>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, u32>(2)?,
                    ))
                },
            )
            .optional()?;
        if let Some((bpm, beats, first_downbeat)) = user {
            return Ok(Some(EffectiveBeatGrid {
                grid: stored_grid(bpm, &beats, first_downbeat)?,
                provenance: AnalysisProvenance::ConfirmedByUser,
            }));
        }
        self.auto_beat_grid(track_id)
    }

    /// The automatic grid of the track's primary file, moved into track time, whether or not
    /// the user has corrected it.
    pub fn auto_beat_grid(&self, track_id: i64) -> Result<Option<EffectiveBeatGrid>, DbError> {
        let auto = self
            .connection
            .query_row(
                "SELECT grid.bpm, grid.beats, grid.first_downbeat, grid.confidence,
                     asset.offset_samples, asset.tempo_ratio, asset.sample_rate
                 FROM asset
                 JOIN beat_grid_auto AS grid ON grid.audio_hash = asset.audio_hash
                 WHERE asset.track_id = ?1 AND asset.is_primary = 1 AND asset.included = 1",
                [track_id],
                |row| {
                    Ok((
                        row.get::<_, f64>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, u32>(2)?,
                        row.get::<_, f64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, f64>(5)?,
                        row.get::<_, Option<u32>>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((bpm, beats, first_downbeat, confidence, offset_samples, tempo_ratio, rate)) =
            auto
        else {
            return Ok(None);
        };
        let grid = stored_grid(bpm, &beats, first_downbeat)?;
        let alignment =
            AssetAlignment::new(offset_samples, tempo_ratio).unwrap_or(AssetAlignment::IDENTITY);
        // A grid is only made from decoded audio, so its file always has a sample rate.
        let grid = match rate {
            Some(rate) if rate > 0 => grid.asset_to_track(&alignment, rate),
            _ => grid,
        };
        Ok(Some(EffectiveBeatGrid {
            grid,
            provenance: AnalysisProvenance::Estimated {
                confidence: confidence as f32,
            },
        }))
    }
}

fn stored_grid(bpm: f64, beats: &[u8], first_downbeat: u32) -> Result<BeatGrid, DbError> {
    let beats_s = decode_beats(beats).ok_or_else(|| DbError::UnknownName {
        column: "beat_grid.beats",
        name: format!("{} bytes (expected a multiple of 8)", beats.len()),
    })?;
    Ok(BeatGrid {
        bpm,
        beats_s,
        first_downbeat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_analysed_test_names_the_analyser_that_runs_last() {
        let name = format!("'{}'", resonance_core::phrase::ANALYSER_NAME);
        assert!(ANALYSED_SQL.contains(&name));
    }

    #[test]
    fn listed_tracks_carry_analysis_and_the_pills_split_on_it() {
        use resonance_core::library::{AudioFormat, ScannedFile};
        use resonance_core::search::{FilterPill, TrackQuery};

        let mut db = Database::open_in_memory().expect("db");
        let source = db.source("music").expect("source");
        let file = |path: &str| ScannedFile {
            path: path.to_owned(),
            size_bytes: 1,
            modified_ns: 1,
            format: AudioFormat::Flac,
            audio: None,
            tags: Vec::new(),
        };
        db.record_scan(source, &[file("a.flac"), file("b.flac"), file("c.flac")])
            .expect("scan");
        let hash = ContentHash::from_bytes([9; 32]);
        db.connection
            .execute(
                "UPDATE asset SET audio_hash = ?1 WHERE path IN ('a.flac', 'b.flac')",
                [hash.as_bytes().as_slice()],
            )
            .expect("hashes");
        let run = |analyser: &str| AnalysisRun {
            key: AnalysisKey {
                analyser: analyser.to_owned(),
                version: "1".to_owned(),
                param_hash: [0; 32],
            },
            status: AnalysisStatus::Done,
            confidence: Some(0.9),
            completed_ns: 1,
        };
        // A pass stopped after beats has not analysed the recording.
        db.record_analysis_run(&hash, &run("beat_grid"))
            .expect("run");
        let paths = |db: &Database, pill| -> Vec<String> {
            let query = TrackQuery {
                pill,
                ..TrackQuery::default()
            };
            db.query_tracks_page(&query, 0, 10)
                .expect("page")
                .into_iter()
                .map(|track| track.file.path)
                .collect()
        };
        assert!(paths(&db, FilterPill::Analysed).is_empty());

        db.record_analysis_run(&hash, &run(resonance_core::phrase::ANALYSER_NAME))
            .expect("run");
        let profile = EnergyProfile {
            curve: vec![1],
            traits: AudioTraits {
                energy: 0.5,
                ..AudioTraits::default()
            },
            crest: MasteringCrest {
                low_db: 1.0,
                mid_db: 1.0,
            },
        };
        db.store_energy_auto(&hash, &profile, 0.9).expect("energy");
        assert_eq!(paths(&db, FilterPill::Analysed), ["a.flac", "b.flac"]);
        assert_eq!(paths(&db, FilterPill::Unanalysed), ["c.flac"]);
        let tracks = db.tracks().expect("tracks");
        let shown: Vec<(bool, Option<u8>)> = tracks
            .iter()
            .map(|track| (track.analysed, track.energy_level))
            .collect();
        assert_eq!(shown, [(true, Some(3)), (true, Some(3)), (false, None)]);

        // Without a grid, both analysed tracks need a check, as Ready's Check the grid has it.
        assert_eq!(paths(&db, FilterPill::NeedsCheck), ["a.flac", "b.flac"]);
        let grid = BeatGrid {
            bpm: 120.0,
            beats_s: vec![0.0, 0.5],
            first_downbeat: 0,
        };
        db.store_beat_grid_auto(&hash, &grid, 0.9).expect("grid");
        assert!(paths(&db, FilterPill::NeedsCheck).is_empty());
        db.store_beat_grid_auto(&hash, &grid, 0.5).expect("grid");
        let a = db.tracks().expect("tracks")[0].track_id;
        db.set_beat_grid_user(a, &grid).expect("user grid");
        assert_eq!(paths(&db, FilterPill::NeedsCheck), ["b.flac"]);
        let confidence: Vec<(bool, Option<f32>)> = db
            .tracks()
            .expect("tracks")
            .iter()
            .map(|track| (track.grid_checked, track.grid_confidence))
            .collect();
        assert_eq!(
            confidence,
            [(true, Some(1.0)), (false, Some(0.5)), (false, None)]
        );
        let below = |percent: f64| TrackQuery {
            filters: vec![resonance_core::filter::FilterTerm::one(
                resonance_core::filter::FieldFilter::new(
                    resonance_core::columns::LibraryColumn::GridConfidence,
                    resonance_core::filter::Condition::Below(percent),
                )
                .expect("filter"),
            )],
            ..TrackQuery::default()
        };
        let found: Vec<String> = db
            .query_tracks_page(&below(75.0), 0, 10)
            .expect("page")
            .into_iter()
            .map(|track| track.file.path)
            .collect();
        assert_eq!(found, ["b.flac"]);
    }

    fn analysed_library() -> (Database, ContentHash) {
        use resonance_core::library::{AudioFormat, ScannedFile, TagField};

        let mut db = Database::open_in_memory().expect("db");
        let source = db.source("music").expect("source");
        let file = |path: &str, tags: Vec<(TagField, String)>| ScannedFile {
            path: path.to_owned(),
            size_bytes: 1,
            modified_ns: 1,
            format: AudioFormat::Flac,
            audio: None,
            tags,
        };
        db.record_scan(
            source,
            &[
                file("a.flac", Vec::new()),
                file("b.flac", vec![(TagField::Bpm, "90".to_owned())]),
                file("c.flac", vec![(TagField::Bpm, "100".to_owned())]),
            ],
        )
        .expect("scan");
        let hash = ContentHash::from_bytes([7; 32]);
        db.connection
            .execute(
                "UPDATE asset SET audio_hash = ?1, is_primary = 1 WHERE path IN ('a.flac', 'b.flac')",
                [hash.as_bytes().as_slice()],
            )
            .expect("hashes");
        (db, hash)
    }

    fn grid(bpm: f64) -> BeatGrid {
        BeatGrid {
            bpm,
            beats_s: (0..64).map(|beat| f64::from(beat) * 60.0 / bpm).collect(),
            first_downbeat: 0,
        }
    }

    #[test]
    fn a_track_without_tags_shows_sorts_and_filters_on_its_analysed_bpm_and_key() {
        use resonance_core::columns::LibraryColumn;
        use resonance_core::filter::{Condition, FieldFilter, FilterTerm};
        use resonance_core::search::{SortDirection, TrackQuery, TrackSortField};

        let (mut db, hash) = analysed_library();
        db.store_beat_grid_auto(&hash, &grid(124.0), 0.9)
            .expect("grid");
        db.store_key_auto(
            &hash,
            &KeyReading {
                key: "8A".parse().expect("key"),
                tuning_cents: 0.0,
                confidence: 0.8,
            },
        )
        .expect("key");

        let rows = db.tracks().expect("tracks");
        let a = rows
            .iter()
            .find(|row| row.file.path == "a.flac")
            .expect("a");
        assert_eq!(a.analysed_bpm, Some(124.0));
        assert_eq!(a.analysed_key.map(Key::camelot).as_deref(), Some("8A"));

        let paths = |db: &Database, query: &TrackQuery| -> Vec<String> {
            db.query_tracks_page(query, 0, 10)
                .expect("page")
                .into_iter()
                .map(|track| track.file.path)
                .collect()
        };
        let by_bpm = TrackQuery {
            sort: TrackSortField::Bpm,
            direction: SortDirection::Asc,
            ..TrackQuery::default()
        };
        // b's tag wins over the analysed tempo it shares with a.
        assert_eq!(paths(&db, &by_bpm), ["b.flac", "c.flac", "a.flac"]);

        let fast = TrackQuery {
            filters: vec![FilterTerm::one(
                FieldFilter::new(
                    LibraryColumn::Bpm,
                    Condition::Range {
                        min: Some(120.0),
                        max: Some(130.0),
                    },
                )
                .expect("filter"),
            )],
            ..TrackQuery::default()
        };
        assert_eq!(paths(&db, &fast), ["a.flac"]);
        assert_eq!(db.library_facets().expect("facets").bpm_max, Some(124.0));

        db.set_beat_grid_user(1, &grid(128.0)).expect("user grid");
        let a = db.tracks().expect("tracks").remove(0);
        assert_eq!(a.analysed_bpm, Some(128.0));
        db.clear_beat_grid_user(1).expect("cleared");
        assert_eq!(db.tracks().expect("tracks")[0].analysed_bpm, Some(124.0));
    }

    #[test]
    fn analysed_values_follow_the_corrected_grid_and_the_recording() {
        let (mut db, hash) = analysed_library();
        assert_eq!(
            db.analysed_values(1).expect("values"),
            AnalysedValues::default()
        );
        db.store_beat_grid_auto(&hash, &grid(124.0), 0.9)
            .expect("grid");
        db.set_beat_grid_user(1, &grid(125.0)).expect("user grid");
        let values = db.analysed_values(1).expect("values");
        let (shown, provenance) = values.grid.expect("grid");
        assert_eq!(shown.bpm, 125.0);
        assert_eq!(provenance, AnalysisProvenance::ConfirmedByUser);
        assert_eq!(db.tracks_of_recording(&hash).expect("tracks"), [1, 2]);
        assert_eq!(db.analysed_tracks().expect("analysed"), [1, 2]);
    }

    #[test]
    fn a_new_key_estimate_replaces_the_old_one() {
        let mut db = Database::open_in_memory().expect("db");
        let hash = ContentHash::from_bytes([3; 32]);
        assert_eq!(db.key_auto(&hash).expect("lookup"), None);
        let first = KeyReading {
            key: "8A".parse().expect("key"),
            tuning_cents: -32.0,
            confidence: 0.9,
        };
        db.store_key_auto(&hash, &first).expect("stored");
        assert_eq!(db.key_auto(&hash).expect("lookup"), Some(first));
        let second = KeyReading {
            key: "1B".parse().expect("key"),
            tuning_cents: 4.5,
            confidence: 0.25,
        };
        db.store_key_auto(&hash, &second).expect("replaced");
        assert_eq!(db.key_auto(&hash).expect("lookup"), Some(second));
    }

    #[test]
    fn bars_and_energy_round_trip_and_a_new_run_replaces_them() {
        let mut db = Database::open_in_memory().expect("db");
        let hash = ContentHash::from_bytes([4; 32]);
        assert_eq!(db.bar_features_auto(&hash).expect("lookup"), None);
        assert_eq!(db.energy_auto(&hash).expect("lookup"), None);
        let bar = BarSummary {
            vocal_activity: 200,
            sub_bass_f0_cents: 1_935,
            local_bpm_x100: 12_800,
            ..BarSummary::EMPTY
        };
        let bars = vec![bar; 192];
        db.store_bar_features_auto(&hash, &bars).expect("stored");
        let stored: Vec<u8> = db
            .connection
            .query_row("SELECT bars FROM bar_features_auto", [], |row| row.get(0))
            .expect("blob");
        assert_eq!(stored.len(), 9_216);
        assert_eq!(db.bar_features_auto(&hash).expect("lookup"), Some(bars));
        db.store_bar_features_auto(&hash, &[BarSummary::EMPTY])
            .expect("replaced");
        assert_eq!(
            db.bar_features_auto(&hash).expect("lookup"),
            Some(vec![BarSummary::EMPTY])
        );

        let profile = EnergyProfile {
            curve: vec![10, 200, 255],
            traits: AudioTraits {
                danceability: 0.75,
                energy: 0.5,
                warmth: 0.25,
                vocal_presence: 0.125,
                groove: 1.0,
            },
            crest: MasteringCrest {
                low_db: 11.5,
                mid_db: 14.25,
            },
        };
        db.store_energy_auto(&hash, &profile, 0.875)
            .expect("stored");
        assert_eq!(
            db.energy_auto(&hash).expect("lookup"),
            Some((profile.clone(), 0.875))
        );
        let flatter = EnergyProfile {
            curve: vec![1],
            ..profile
        };
        db.store_energy_auto(&hash, &flatter, 0.5)
            .expect("replaced");
        assert_eq!(db.energy_auto(&hash).expect("lookup"), Some((flatter, 0.5)));
    }
}
