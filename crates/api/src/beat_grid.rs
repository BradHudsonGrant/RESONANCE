//! The grid editor in the Inspector: the grid a track shows, the user's corrections to it, the
//! metronome that clicks along with the preview, and the full waveform the editor zooms into.
//!
//! Grids are stored in track time. The editor works in the time of the file the track plays,
//! the one its waveform and the preview's playhead show, so times cross between the two here.

use resonance_core::analysis::{AnalysisProvenance, BeatGrid};
use resonance_core::beat_grid::needs_grid_check;
use resonance_core::grid_edit::{self, GridEdit, TempoFactor};
use resonance_core::identity::AssetAlignment;
use resonance_db::{Database, EffectiveBeatGrid, TrackRow};
use resonance_engine::{DeckId, EngineError};

use crate::Api;
use crate::analysis_tags::propose_analysed_tags;
use crate::command::{BeatGridEdit, ShownBeatGrid, TrackBeatGrid};
use crate::error::ApiError;
use crate::mix_frame;

pub(crate) fn track_row(library: &Database, track_id: i64) -> Result<TrackRow, ApiError> {
    library
        .track_by_id(track_id)
        .map_err(ApiError::library_unreadable)?
        .ok_or_else(|| ApiError::invalid_input(format!("Track {track_id} is not in the library.")))
}

/// How the track's file lines up with track time.
pub(crate) struct Timeline {
    alignment: AssetAlignment,
    rate: u32,
    /// The file's length, in its own seconds.
    duration_s: f64,
}

impl Timeline {
    pub(crate) fn of(library: &Database, track_id: i64, row: &TrackRow) -> Result<Self, ApiError> {
        let alignment = library
            .track_identity(track_id)
            .map_err(ApiError::library_unreadable)?
            .map(|identity| identity.alignment())
            .unwrap_or(AssetAlignment::IDENTITY);
        let audio = row.file.audio;
        Ok(Self {
            alignment,
            rate: audio
                .and_then(|audio| audio.sample_rate)
                .filter(|rate| *rate > 0)
                .unwrap_or(44_100),
            duration_s: audio.map_or(0.0, |audio| audio.duration_ms as f64 / 1000.0),
        })
    }

    pub(crate) fn to_file(&self, track_s: f64) -> f64 {
        self.alignment.track_to_asset_seconds(track_s, self.rate)
    }

    pub(crate) fn to_track(&self, file_s: f64) -> f64 {
        self.alignment.asset_to_track_seconds(file_s, self.rate)
    }

    pub(crate) fn file_beats(&self, grid: &BeatGrid) -> Vec<f64> {
        grid.beats_s
            .iter()
            .map(|beat| self.to_file(*beat))
            .collect()
    }

    fn edit_in_track_time(&self, edit: BeatGridEdit) -> GridEdit {
        match edit {
            BeatGridEdit::Confirm => GridEdit::Confirm,
            BeatGridEdit::Shift { delta_ms } => GridEdit::Shift {
                delta_ms: delta_ms * self.alignment.tempo_ratio(),
            },
            BeatGridEdit::Halve => GridEdit::ScaleTempo {
                factor: TempoFactor::Half,
            },
            BeatGridEdit::Double => GridEdit::ScaleTempo {
                factor: TempoFactor::Double,
            },
            BeatGridEdit::SetDownbeat { at_s } => GridEdit::SetDownbeat {
                at_s: self.to_track(at_s),
            },
            BeatGridEdit::TapTempo { taps_s } => GridEdit::TapTempo {
                taps_s: taps_s.iter().map(|tap| self.to_track(*tap)).collect(),
            },
            BeatGridEdit::AddWarpMarker { at_s } => GridEdit::AddWarpMarker {
                at_s: self.to_track(at_s),
            },
            BeatGridEdit::MoveWarpMarker { beat, to_s } => GridEdit::MoveWarpMarker {
                beat,
                to_s: self.to_track(to_s),
            },
        }
    }
}

fn shown(effective: &EffectiveBeatGrid, timeline: &Timeline) -> ShownBeatGrid {
    let (confirmed, confidence) = match effective.provenance {
        AnalysisProvenance::ConfirmedByUser => (true, None),
        AnalysisProvenance::Estimated { confidence } => (false, Some(confidence)),
    };
    ShownBeatGrid {
        bpm: effective.grid.bpm,
        beats_s: timeline.file_beats(&effective.grid),
        first_downbeat: effective.grid.first_downbeat,
        warp_markers: grid_edit::warp_markers(&effective.grid),
        variable: effective.grid.is_variable(),
        confirmed,
        confidence,
        needs_check: needs_grid_check(effective.provenance),
    }
}

fn track_beat_grid(library: &Database, track_id: i64) -> Result<TrackBeatGrid, ApiError> {
    let row = track_row(library, track_id)?;
    let timeline = Timeline::of(library, track_id, &row)?;
    let grid = library
        .effective_beat_grid(track_id)
        .map_err(ApiError::library_unreadable)?;
    let has_auto = library
        .auto_beat_grid(track_id)
        .map_err(ApiError::library_unreadable)?
        .is_some();
    Ok(TrackBeatGrid {
        track_id,
        duration_s: timeline.duration_s,
        grid: grid.map(|grid| shown(&grid, &timeline)),
        has_auto,
    })
}

impl Api {
    pub(crate) fn beat_grid(&self, track_id: i64) -> Result<TrackBeatGrid, ApiError> {
        track_beat_grid(&self.locked_library(), track_id)
    }

    pub(crate) fn edit_beat_grid(
        &self,
        track_id: i64,
        edit: BeatGridEdit,
    ) -> Result<TrackBeatGrid, ApiError> {
        let mut library = self.locked_library();
        let row = track_row(&library, track_id)?;
        let timeline = Timeline::of(&library, track_id, &row)?;
        let current = library
            .effective_beat_grid(track_id)
            .map_err(ApiError::library_unreadable)?
            .map(|effective| effective.grid);
        let edited = grid_edit::apply(
            current.as_ref(),
            &timeline.edit_in_track_time(edit),
            timeline.to_track(timeline.duration_s),
        )
        .map_err(ApiError::invalid_input)?;
        library
            .set_beat_grid_user(track_id, &edited)
            .map_err(ApiError::library_unreadable)?;
        propose_analysed_tags(&mut library, &[track_id]).map_err(ApiError::library_unreadable)?;
        track_beat_grid(&library, track_id)
    }

    pub(crate) fn reset_beat_grid(&self, track_id: i64) -> Result<TrackBeatGrid, ApiError> {
        let mut library = self.locked_library();
        track_row(&library, track_id)?;
        library
            .clear_beat_grid_user(track_id)
            .map_err(ApiError::library_unreadable)?;
        propose_analysed_tags(&mut library, &[track_id]).map_err(ApiError::library_unreadable)?;
        track_beat_grid(&library, track_id)
    }

    /// Clicks on the track's grid while the preview plays it. Returns whether it is clicking,
    /// which it is not when the preview holds another track or the track has no grid.
    pub(crate) fn preview_metronome(&self, track_id: i64, on: bool) -> Result<bool, ApiError> {
        let (path, beats) = {
            let library = self.locked_library();
            let row = track_row(&library, track_id)?;
            let path =
                resonance_library::identity::full_asset_path(&row.source_folder, &row.file.path);
            let beats = if on {
                let timeline = Timeline::of(&library, track_id, &row)?;
                library
                    .effective_beat_grid(track_id)
                    .map_err(ApiError::library_unreadable)?
                    .map(|effective| {
                        (
                            timeline.file_beats(&effective.grid),
                            effective.grid.first_downbeat,
                        )
                    })
            } else {
                None
            };
            (path, beats)
        };
        self.mix
            .preview_metronome(&path, beats)
            .map_err(ApiError::audio_failed)
    }

    /// The whole waveform of the track's file, as a waveform frame (`mix_frame`), for the grid
    /// editor to zoom into. Decoding a whole file takes a moment, so it runs only when asked.
    pub fn track_waveform(&self, track_id: i64) -> Result<Vec<u8>, ApiError> {
        let path = {
            let library = self.locked_library();
            let row = track_row(&library, track_id)?;
            resonance_library::identity::full_asset_path(&row.source_folder, &row.file.path)
        };
        if !path.exists() {
            return Err(ApiError::file_missing());
        }
        // The inspector says why in one line, so the reason goes without the file's full path.
        let waveform = resonance_engine::track_waveform(&path).map_err(|error| match error {
            EngineError::Unreadable { reason, .. } => ApiError::waveform_unreadable(reason),
            other => ApiError::waveform_unreadable(other),
        })?;
        Ok(mix_frame::waveform(DeckId::A, 0, &waveform))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use resonance_core::analysis::{AnalysisKey, AnalysisRun, AnalysisStatus};
    use resonance_fixtures::signal::Signal;

    use super::*;
    use crate::command::{
        AnalysisTagSettings, KeyNotationName, Request, Response, TagName, TagProvenance,
    };

    const SECONDS: f64 = 32.0;

    fn constant(bpm: f64, first_s: f64) -> BeatGrid {
        let period = 60.0 / bpm;
        BeatGrid {
            bpm,
            beats_s: (0..)
                .map(|beat| first_s + f64::from(beat) * period)
                .take_while(|beat| *beat < SECONDS)
                .collect(),
            first_downbeat: 0,
        }
    }

    /// A scanned and identified 32-second track, its automatic grid at 64 BPM (half the real
    /// tempo, as a beat tracker can get it) under run `version` of the analyser.
    fn analysed(folder: &str) -> (Api, i64) {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(folder);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Signal::tone(110.0, SECONDS, -6.0, 44_100)
            .write_flac(&folder.join("vinyl rip.flac"))
            .unwrap();
        let api = Api::new_silent(Database::open_in_memory().unwrap());
        api.handle(Request::Scan {
            folder: folder.to_string_lossy().into_owned(),
        })
        .unwrap();
        api.handle(Request::Identify).unwrap();
        let track_id = api.locked_library().tracks().unwrap()[0].track_id;
        analyse(&api, track_id, "1", &constant(64.0, 0.02), 0.6);
        (api, track_id)
    }

    /// Stores an analyser run and its grid, as an analysis job does.
    fn analyse(api: &Api, track_id: i64, version: &str, grid: &BeatGrid, confidence: f32) {
        let mut library = api.locked_library();
        let hash = library
            .track_identity(track_id)
            .unwrap()
            .and_then(|identity| identity.identity)
            .and_then(|identity| identity.audio)
            .unwrap()
            .hash;
        let run = AnalysisRun {
            key: AnalysisKey {
                analyser: "beat_grid".to_owned(),
                version: version.to_owned(),
                param_hash: [1; 32],
            },
            status: AnalysisStatus::Done,
            confidence: Some(confidence),
            completed_ns: 1,
        };
        library.record_analysis_run(&hash, &run).unwrap();
        library
            .store_beat_grid_auto(&hash, grid, confidence)
            .unwrap();
    }

    fn proposed(api: &Api, track_id: i64) -> Vec<(TagName, String, String)> {
        let Response::StagingDiff(diff) = api.handle(Request::StagingDiff { track_id }).unwrap()
        else {
            panic!("expected the staging diff");
        };
        diff.fields
            .into_iter()
            .filter(|field| field.changes)
            .map(|field| {
                (
                    field.field,
                    field.proposed_value.unwrap_or_default(),
                    field.provider.unwrap_or_default(),
                )
            })
            .collect()
    }

    #[test]
    fn the_analysed_tempo_shows_as_an_estimate_and_follows_a_corrected_grid_into_the_review() {
        let (api, track_id) = analysed("analysed-bpm-proposal");
        // Saving changed settings proposes every analysed track again.
        api.handle(Request::SetAnalysisTagSettings {
            settings: AnalysisTagSettings {
                key_notation: KeyNotationName::Musical,
                energy_field: None,
                energy_fields: Vec::new(),
            },
        })
        .unwrap();
        let shown = crate::library_track(&api.locked_library().tracks().unwrap()[0]);
        assert_eq!(shown.bpm, Some(64.0));
        assert_eq!(shown.bpm_source, TagProvenance::Analysis);
        assert_eq!(
            proposed(&api, track_id),
            [(TagName::Bpm, "64".to_owned(), "analysis".to_owned())]
        );

        edit(&api, track_id, BeatGridEdit::Double);
        assert_eq!(
            proposed(&api, track_id),
            [(TagName::Bpm, "128".to_owned(), "analysis".to_owned())]
        );
        let shown = crate::library_track(&api.locked_library().tracks().unwrap()[0]);
        assert_eq!(shown.bpm, Some(128.0));
    }
    fn edit(api: &Api, track_id: i64, edit: BeatGridEdit) -> TrackBeatGrid {
        match api
            .handle(Request::EditBeatGrid { track_id, edit })
            .unwrap()
        {
            Response::EditBeatGrid(grid) => grid,
            other => panic!("expected the edited grid, got {other:?}"),
        }
    }

    fn shown_grid(api: &Api, track_id: i64) -> TrackBeatGrid {
        match api.handle(Request::BeatGrid { track_id }).unwrap() {
            Response::BeatGrid(grid) => grid,
            other => panic!("expected the grid, got {other:?}"),
        }
    }

    #[test]
    fn corrections_survive_a_new_analysis_until_reset() {
        let (api, track_id) = analysed("api-grid-reanalysis");
        let before = shown_grid(&api, track_id);
        let auto = before.grid.as_ref().unwrap();
        assert!(!auto.confirmed);
        assert_eq!(auto.confidence, Some(0.6));
        assert_eq!(auto.bpm, 64.0);
        assert!((before.duration_s - SECONDS).abs() < 0.01);

        // Double the tempo, put bar 1 on the second beat, and pin a beat that drifted late.
        edit(&api, track_id, BeatGridEdit::Double);
        let downbeat_s = shown_grid(&api, track_id).grid.unwrap().beats_s[1];
        edit(
            &api,
            track_id,
            BeatGridEdit::SetDownbeat {
                at_s: downbeat_s + 0.05,
            },
        );
        let drifted = shown_grid(&api, track_id).grid.unwrap().beats_s[40] + 0.03;
        let corrected = edit(
            &api,
            track_id,
            BeatGridEdit::AddWarpMarker { at_s: drifted },
        );
        let mine = corrected.grid.clone().unwrap();
        assert!(mine.confirmed);
        assert_eq!(mine.first_downbeat, 1);
        assert_eq!(mine.warp_markers, vec![40]);
        assert!((mine.beats_s[40] - drifted).abs() < 1e-9);
        assert!((mine.beats_s[2] - mine.beats_s[1] - 60.0 / 128.0).abs() < 0.001);

        // The analyser runs again under a new version and finds something else entirely.
        analyse(&api, track_id, "2", &constant(90.0, 0.3), 0.95);
        let after = shown_grid(&api, track_id);
        assert_eq!(after.grid, corrected.grid);
        assert!(after.has_auto);

        let reset = match api.handle(Request::ResetBeatGrid { track_id }).unwrap() {
            Response::ResetBeatGrid(grid) => grid,
            other => panic!("expected the reset grid, got {other:?}"),
        };
        let fresh = reset.grid.unwrap();
        assert!(!fresh.confirmed);
        assert_eq!(fresh.bpm, 90.0);
    }

    #[test]
    fn tapping_makes_a_grid_for_an_unanalysed_track_and_bad_edits_are_refused() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/api-tap");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Signal::tone(110.0, 8.0, -6.0, 44_100)
            .write_wav(&folder.join("untouched.wav"))
            .unwrap();
        let api = Api::new_silent(Database::open_in_memory().unwrap());
        api.handle(Request::Scan {
            folder: folder.to_string_lossy().into_owned(),
        })
        .unwrap();
        let track_id = api.locked_library().tracks().unwrap()[0].track_id;
        assert_eq!(shown_grid(&api, track_id).grid, None);

        let refused = api.handle(Request::EditBeatGrid {
            track_id,
            edit: BeatGridEdit::Halve,
        });
        assert!(refused.is_err());

        let tapped = edit(
            &api,
            track_id,
            BeatGridEdit::TapTempo {
                taps_s: vec![1.0, 1.5, 2.0, 2.5, 3.0],
            },
        );
        let grid = tapped.grid.unwrap();
        assert_eq!(grid.bpm, 120.0);
        assert!(grid.confirmed);
        assert!(!tapped.has_auto);
        assert!(grid.beats_s.iter().all(|beat| (0.0..8.0).contains(beat)));

        // Clicking needs the track in the preview.
        let off = api.handle(Request::PreviewMetronome { track_id, on: true });
        assert_eq!(off.unwrap(), Response::PreviewMetronome(false));
        api.handle(Request::PreviewLoadAndPlay {
            track_id,
            start_ms: None,
        })
        .unwrap();
        let on = api.handle(Request::PreviewMetronome { track_id, on: true });
        assert_eq!(on.unwrap(), Response::PreviewMetronome(true));

        let frame = api.track_waveform(track_id).unwrap();
        let bins = u32::from_le_bytes(frame[12..16].try_into().unwrap());
        assert_eq!(bins, 8 * resonance_core::waveform::BINS_PER_SECOND);
    }
}
