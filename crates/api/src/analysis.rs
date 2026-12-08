//! Runs the analysers on library tracks and reads their results back. The analysis crate knows
//! nothing of the library, and the library nothing of the analysers, so they meet here.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use resonance_analysis::bars::BarFeatures;
use resonance_analysis::beats::{self, BeatTracker};
use resonance_analysis::key::KeyDetector;
use resonance_analysis::phrases::Phrases;
use resonance_analysis::registry::ModelRegistry;
use resonance_analysis::runtime::ModelSession;
use resonance_analysis::track::TrackAudio;
use resonance_analysis::{Analyser, AnalysisError};
use resonance_core::analysis::{AnalysisKey, AnalysisProvenance, AnalysisRun, AnalysisStatus};
use resonance_core::analysis_display::{
    NoteFacts, analysis_notes, bar_at, cue_time_label, is_low_confidence, phrase_label, span_label,
    tempo_drift_bpm, tuning_hint,
};
use resonance_core::analysis_order::{AnalysisFocus, AnalysisQueue};
use resonance_core::analysis_stage::{
    AnalysisStage, AnalysisStep, PendingAnalysis, TrackAnalysisState, track_analysis_state,
};
use resonance_core::bar_summary::SectionRole;
use resonance_core::beat_grid::needs_grid_check;
use resonance_core::identity::ContentHash;
use resonance_core::jobs::{JOB_KIND_ANALYSE_LIBRARY, JobTier, NewJob};
use resonance_core::phrase::{CueProposalKind, PhraseEdges};
use resonance_core::replace::CueKind;
use resonance_core::search::TrackQuery;
use resonance_db::{AnalysisCandidate, Database, DbError};
use resonance_jobs::{JobExecution, JobInterrupt, JobOutcome};
use resonance_library::identity::{DecodedFile, decode_file, full_asset_path};
use serde::{Deserialize, Serialize};

use crate::analysis_tags::propose_analysed_tags;
use crate::command::{
    ActivitySnapshot, AnalysedEdges, AnalysedEnergy, AnalysedGrid, AnalysedKey, AnalysedPhrase,
    AnalysedTraits, AnalysisNote, AnalysisSource, CueProposalKindName, PhraseRoleName,
    TrackAnalysis, TrackAnalysisProgress, TrackCueProposal,
};
use crate::error::ApiError;
use crate::{Api, LibraryCore};

/// How often the library is told that analysed tracks changed while a job runs.
const LIBRARY_PUSH_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Default, Serialize, Deserialize)]
struct AnalyseJobPayload {
    /// Empty means every track.
    #[serde(default)]
    track_ids: Vec<i64>,
}

pub(crate) fn analyse_library_job(track_ids: Vec<i64>) -> Result<NewJob, ApiError> {
    let label = match track_ids.len() {
        0 => "Analyse the library".to_owned(),
        1 => "Analyse 1 track".to_owned(),
        count => format!("Analyse {count} tracks"),
    };
    let total_items = (!track_ids.is_empty()).then_some(track_ids.len() as u64);
    let payload_json =
        serde_json::to_string(&AnalyseJobPayload { track_ids }).map_err(ApiError::internal)?;
    Ok(NewJob {
        kind: JOB_KIND_ANALYSE_LIBRARY.to_owned(),
        // The beat model runs on the GPU when there is one, so analysis jobs run one at a time.
        tier: JobTier::Heavy,
        label,
        payload_json,
        total_items,
    })
}

#[derive(Debug)]
pub enum LibraryAnalysisError {
    /// The model could not be fetched or opened.
    Model(AnalysisError),
    Library(DbError),
}

impl fmt::Display for LibraryAnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(source) => write!(f, "The beat model could not be loaded. {source}"),
            Self::Library(source) => write!(f, "The library could not be read. {source}"),
        }
    }
}

impl std::error::Error for LibraryAnalysisError {}

impl From<DbError> for LibraryAnalysisError {
    fn from(source: DbError) -> Self {
        Self::Library(source)
    }
}

/// What one pass over the library did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AnalysisReport {
    /// Recordings decoded and analysed.
    pub analysed: u64,
    /// Recordings the same analysers had already run on.
    pub cached: u64,
    /// Recordings that could not be decoded.
    pub unreadable: u64,
    /// Recordings with no beat grid, so nothing after beats could run.
    pub no_grid: u64,
}

impl AnalysisReport {
    pub fn done(&self) -> u64 {
        self.analysed + self.cached + self.unreadable
    }
}

/// The analysers, loaded once for a pass over many tracks.
pub struct LibraryAnalyser {
    tracker: BeatTracker,
}

impl LibraryAnalyser {
    /// Loads the beat model from the data folder, fetching it on first use.
    pub fn open(data_folder: &Path) -> Result<Self, LibraryAnalysisError> {
        let registry = ModelRegistry::new(data_folder, vec![beats::model_spec()], false);
        let weights = registry
            .weights(beats::MODEL_ID)
            .map_err(LibraryAnalysisError::Model)?;
        let session = ModelSession::open(&weights, &registry.tensorrt_cache())
            .map_err(LibraryAnalysisError::Model)?;
        Ok(Self {
            tracker: BeatTracker::new(session),
        })
    }

    /// The beat model's session, to say where it runs.
    pub fn beat_model(&self) -> &ModelSession {
        self.tracker.session()
    }

    /// Analyses the primary file of every track, or only of `track_ids` when given. A recording
    /// is decoded once even when several tracks share it, and one every analyser has run on
    /// before with its current version and settings is skipped. `focus` says which go first and
    /// is read again before each track. `progress` hears how many
    /// candidates are done out of how many, and the track and stage reached as each stage
    /// starts. `abort` stops between recordings, and an interrupt from `progress` between stages.
    pub fn analyse_library(
        &mut self,
        library: &Mutex<Database>,
        track_ids: Option<&[i64]>,
        focus: &Mutex<AnalysisFocus>,
        abort: &AtomicBool,
        mut progress: impl FnMut(&AnalysisReport, u64, Option<AnalysisStep>) -> Result<(), JobInterrupt>,
    ) -> Result<Result<AnalysisReport, JobInterrupt>, LibraryAnalysisError> {
        let candidates = lock(library).analysis_candidates(track_ids)?;
        let total = candidates.len() as u64;
        let keys = current_keys();
        let mut report = AnalysisReport::default();
        let mut seen: HashSet<ContentHash> = HashSet::new();
        let added: Vec<(i64, i64)> = candidates
            .iter()
            .map(|candidate| (candidate.track_id, candidate.added_ns))
            .collect();
        let mut queue = AnalysisQueue::new(&added);
        loop {
            if abort.load(Ordering::Acquire) {
                return Ok(Err(JobInterrupt::Cancelled));
            }
            if let Err(interrupt) = progress(&report, total, None) {
                return Ok(Err(interrupt));
            }
            // Taken after the wait above, which a paused job can spend hours in.
            let next = queue.take(&focus.lock().unwrap_or_else(PoisonError::into_inner));
            let Some(candidate) = next.map(|place| &candidates[place]) else {
                return Ok(Ok(report));
            };
            let first_time = seen.insert(candidate.audio_hash);
            if !first_time || all_cached(&lock(library), &candidate.audio_hash, &keys)? {
                report.cached += 1;
                // Analysed before its values were proposed, or shares a recording analysed
                // earlier in this pass.
                propose_analysed_tags(&mut lock(library), &[candidate.track_id])?;
                continue;
            }
            let mut stage_reached = |stage| {
                let step = AnalysisStep {
                    track_id: candidate.track_id,
                    stage,
                };
                progress(&report, total, Some(step))
            };
            match self.analyse_recording(library, candidate, &keys, &mut stage_reached)? {
                Outcome::Analysed => report.analysed += 1,
                Outcome::NoGrid => {
                    report.analysed += 1;
                    report.no_grid += 1;
                }
                Outcome::Unreadable => report.unreadable += 1,
                Outcome::Interrupted(interrupt) => return Ok(Err(interrupt)),
            }
        }
    }

    /// Decodes one file, reads its spectrum once, and runs beats, key, bar features and phrases
    /// on it in that order, each using what the one before found. The library is locked only to store results.
    fn analyse_recording(
        &mut self,
        library: &Mutex<Database>,
        candidate: &AnalysisCandidate,
        keys: &[AnalysisKey; 4],
        stage_reached: &mut dyn FnMut(AnalysisStage) -> Result<(), JobInterrupt>,
    ) -> Result<Outcome, LibraryAnalysisError> {
        let [beat_key, key_key, bars_key, phrases_key] = keys;
        let hash = &candidate.audio_hash;
        let path = full_asset_path(&candidate.source_folder, &candidate.path);
        macro_rules! reach {
            ($stage:expr) => {
                if let Err(interrupt) = stage_reached($stage) {
                    return Ok(Outcome::Interrupted(interrupt));
                }
            };
        }
        reach!(AnalysisStage::Decoding);
        // A file that cannot be decoded now may be fixed or replaced, so nothing is recorded
        // and the next pass tries it again.
        let Ok(decoded) = decode_file(&path) else {
            return Ok(Outcome::Unreadable);
        };
        let (samples, rate, channels) = (&decoded.samples, decoded.sample_rate, decoded.channels);

        reach!(AnalysisStage::Beats);
        let audio = TrackAudio::from_interleaved(samples, rate, channels)
            .map_err(LibraryAnalysisError::Model)?;
        let estimate = self
            .tracker
            .track(audio.beats())
            .map_err(LibraryAnalysisError::Model)?;
        let Some(estimate) = estimate else {
            let mut db = lock(library);
            for key in keys {
                db.record_analysis_run(hash, &run(key, AnalysisStatus::Failed, None))?;
            }
            return Ok(Outcome::NoGrid);
        };
        let grid = &estimate.grid;
        lock(library).store_beat_grid_auto(hash, grid, estimate.confidence)?;
        lock(library).record_analysis_run(
            hash,
            &run(beat_key, AnalysisStatus::Done, Some(estimate.confidence)),
        )?;

        let bar_starts: Vec<f64> = (0..)
            .map_while(|bar| {
                grid.bar_start_s(bar)
                    .filter(|start| *start <= decoded_seconds(&decoded))
            })
            .collect();
        reach!(AnalysisStage::Key);
        // A key that cannot be read leaves the bars untuned, which is how they were measured
        // before tuning was known.
        let key = KeyDetector.detect(audio.key(), &bar_starts);
        {
            let mut db = lock(library);
            match &key {
                Some(found) => {
                    db.store_key_auto(hash, &found.reading)?;
                    db.record_analysis_run(
                        hash,
                        &run(
                            key_key,
                            AnalysisStatus::Done,
                            Some(found.reading.confidence),
                        ),
                    )?;
                }
                None => {
                    db.record_analysis_run(hash, &run(key_key, AnalysisStatus::Failed, None))?
                }
            }
        }
        let tuning_cents = key.map_or(0.0, |found| f64::from(found.reading.tuning_cents));

        reach!(AnalysisStage::BarFeatures);
        let bars = BarFeatures.analyse(&audio.into_bars(tuning_cents), grid);
        {
            let mut db = lock(library);
            db.store_bar_features_auto(hash, &bars.bars)?;
            db.store_energy_auto(hash, &bars.profile, estimate.confidence)?;
            db.record_analysis_run(
                hash,
                &run(bars_key, AnalysisStatus::Done, Some(estimate.confidence)),
            )?;
        }

        reach!(AnalysisStage::Phrases);
        let phrases = Phrases.analyse(&bars, samples, rate, channels);
        let confidence = mean_confidence(&phrases.phrases);
        let mut db = lock(library);
        db.store_phrases_auto(hash, &phrases)?;
        db.record_analysis_run(hash, &run(phrases_key, AnalysisStatus::Done, confidence))?;
        let tracks = db.tracks_of_recording(hash)?;
        propose_analysed_tags(&mut db, &tracks)?;
        Ok(Outcome::Analysed)
    }
}

enum Outcome {
    Analysed,
    NoGrid,
    Unreadable,
    Interrupted(JobInterrupt),
}

fn decoded_seconds(decoded: &DecodedFile) -> f64 {
    let frames = decoded.samples.len() / decoded.channels.max(1);
    frames as f64 / f64::from(decoded.sample_rate.max(1))
}

fn mean_confidence(phrases: &[resonance_core::phrase::Phrase]) -> Option<f32> {
    (!phrases.is_empty())
        .then(|| phrases.iter().map(|phrase| phrase.confidence).sum::<f32>() / phrases.len() as f32)
}

/// The keys every analyser caches under. They depend only on versions and settings, so they
/// are known without loading the beat model.
fn current_keys() -> [AnalysisKey; 4] {
    [
        beats::analyser_key(),
        KeyDetector.key(),
        BarFeatures.key(),
        Phrases.key(),
    ]
}

fn all_cached(db: &Database, hash: &ContentHash, keys: &[AnalysisKey]) -> Result<bool, DbError> {
    for key in keys {
        if db.analysis_run(hash, key)?.is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn run(key: &AnalysisKey, status: AnalysisStatus, confidence: Option<f32>) -> AnalysisRun {
    AnalysisRun {
        key: key.clone(),
        status,
        confidence: confidence.map(|value| value.clamp(0.0, 1.0)),
        completed_ns: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                i64::try_from(since.as_nanos()).unwrap_or(i64::MAX)
            }),
    }
}

fn lock(library: &Mutex<Database>) -> std::sync::MutexGuard<'_, Database> {
    library.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn execute_analyse_job(exec: &JobExecution<'_>, core: &LibraryCore) -> JobOutcome {
    let payload: AnalyseJobPayload = match serde_json::from_str(&exec.job().payload_json) {
        Ok(payload) => payload,
        Err(error) => return JobOutcome::Failed(ApiError::bad_request(error).message),
    };
    let Some(data_folder) = core.data_folder() else {
        return JobOutcome::Failed(
            "Analysis needs the app's data folder to keep its beat model in.".to_owned(),
        );
    };
    let mut analyser = match LibraryAnalyser::open(&data_folder) {
        Ok(analyser) => analyser,
        Err(error) => return JobOutcome::Failed(error.to_string()),
    };
    let track_ids = (!payload.track_ids.is_empty()).then_some(payload.track_ids.as_slice());
    let mut last_push: Option<Instant> = None;
    let mut last_analysed = 0;
    let job_id = exec.job().id;
    let result = analyser.analyse_library(
        &core.library,
        track_ids,
        &core.analysis_focus,
        exec.abort_flag(),
        |report, total, step| {
            let _ = exec.report_progress(report.done(), Some(total));
            if core.set_analysis_step(job_id, step) {
                exec.push_progress();
            }
            if report.analysed > last_analysed
                && last_push.is_none_or(|at| at.elapsed() >= LIBRARY_PUSH_INTERVAL)
            {
                last_analysed = report.analysed;
                last_push = Some(Instant::now());
                core.watch_revisions.send_modify(|revision| *revision += 1);
            }
            exec.wait_if_paused()
        },
    );
    core.set_analysis_step(job_id, None);
    match result {
        Ok(Ok(report)) => {
            if report.analysed > last_analysed {
                core.watch_revisions.send_modify(|revision| *revision += 1);
            }
            JobOutcome::Completed {
                done_items: report.done(),
                total_items: Some(report.done()),
            }
        }
        Ok(Err(JobInterrupt::Cancelled)) if exec.is_cancelled() => JobOutcome::Cancelled,
        Ok(Err(_)) => JobOutcome::Interrupted,
        Err(error) => JobOutcome::Failed(error.to_string()),
    }
}

impl Api {
    pub(crate) fn analyse(&self, track_ids: &[i64]) -> Result<ActivitySnapshot, ApiError> {
        let mut unique = Vec::with_capacity(track_ids.len());
        for id in track_ids {
            if !unique.contains(id) {
                unique.push(*id);
            }
        }
        let job = analyse_library_job(unique)?;
        self.jobs
            .enqueue_coalesced(&job)
            .map_err(crate::jobs::job_api_error)?;
        self.jobs_snapshot()
    }

    /// Says what the user is looking at, so a running analysis takes those tracks first.
    pub(crate) fn focus_analysis(
        &self,
        selected: Option<i64>,
        collection_id: Option<i64>,
        in_view: Vec<i64>,
    ) -> Result<(), ApiError> {
        let playlist = match collection_id {
            Some(_) => lock(&self.core.library)
                .query_track_ids(
                    &TrackQuery {
                        collection_id,
                        ..TrackQuery::default()
                    },
                    0,
                    None,
                )
                .map_err(ApiError::library_unreadable)?,
            None => Vec::new(),
        };
        *self
            .core
            .analysis_focus
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = AnalysisFocus {
            selected,
            playlist,
            in_view,
        };
        Ok(())
    }

    pub(crate) fn track_analysis(&self, track_id: i64) -> Result<TrackAnalysis, ApiError> {
        let analysis = {
            let db = lock(&self.core.library);
            read_track_analysis(&db, track_id).map_err(ApiError::library_unreadable)?
        };
        self.with_progress(analysis)
    }

    /// Adds where the track stands with the queued and running analysis jobs.
    fn with_progress(&self, mut analysis: TrackAnalysis) -> Result<TrackAnalysis, ApiError> {
        let snapshot = self.jobs.snapshot().map_err(crate::jobs::job_api_error)?;
        let payloads: Vec<(i64, AnalyseJobPayload)> = snapshot
            .active
            .iter()
            .filter(|job| job.kind == JOB_KIND_ANALYSE_LIBRARY)
            .filter_map(|job| Some((job.id, serde_json::from_str(&job.payload_json).ok()?)))
            .collect();
        let pending: Vec<PendingAnalysis<'_>> = payloads
            .iter()
            .map(|(job_id, payload)| PendingAnalysis {
                track_ids: &payload.track_ids,
                step: self.core.analysis_step(*job_id),
            })
            .collect();
        analysis.progress =
            match track_analysis_state(analysis.track_id, analysis.analysed, &pending) {
                TrackAnalysisState::Idle => TrackAnalysisProgress::Idle,
                TrackAnalysisState::Queued => TrackAnalysisProgress::Queued,
                TrackAnalysisState::Analysing(stage) => TrackAnalysisProgress::Analysing {
                    label: stage.label().to_owned(),
                },
            };
        Ok(analysis)
    }

    pub(crate) fn accept_proposed_cue(
        &self,
        track_id: i64,
        proposal_id: i64,
    ) -> Result<TrackAnalysis, ApiError> {
        let mut db = lock(&self.core.library);
        let accepted = db
            .accept_proposed_cue(track_id, proposal_id, CueKind::Memory)
            .map_err(ApiError::library_unreadable)?;
        if accepted.is_none() {
            return Err(ApiError::invalid_input(
                "That proposed cue is no longer on this track.",
            ));
        }
        let analysis = read_track_analysis(&db, track_id).map_err(ApiError::library_unreadable)?;
        drop(db);
        self.with_progress(analysis)
    }

    pub(crate) fn dismiss_proposed_cue(
        &self,
        track_id: i64,
        proposal_id: i64,
    ) -> Result<TrackAnalysis, ApiError> {
        let mut db = lock(&self.core.library);
        let dismissed = db
            .dismiss_proposed_cue(track_id, proposal_id)
            .map_err(ApiError::library_unreadable)?;
        if !dismissed {
            return Err(ApiError::invalid_input(
                "That proposed cue is no longer on this track.",
            ));
        }
        let analysis = read_track_analysis(&db, track_id).map_err(ApiError::library_unreadable)?;
        drop(db);
        self.with_progress(analysis)
    }
}

/// Every analysis result for a track, moved into track time. Phrases and the energy curve are
/// placed on the grid the track plays to, so a user's corrected grid moves them with it.
pub fn read_track_analysis(db: &Database, track_id: i64) -> Result<TrackAnalysis, DbError> {
    let grid = db.effective_beat_grid(track_id)?;
    let mut analysis = TrackAnalysis {
        track_id,
        analysed: false,
        grid: grid.as_ref().map(|effective| AnalysedGrid {
            bpm: effective.grid.bpm,
            beats_s: effective.grid.beats_s.clone(),
            first_downbeat: effective.grid.first_downbeat,
            source: match effective.provenance {
                AnalysisProvenance::Estimated { confidence } => AnalysisSource::Estimated {
                    confidence,
                    low: needs_grid_check(effective.provenance),
                },
                AnalysisProvenance::ConfirmedByUser => AnalysisSource::Confirmed,
            },
        }),
        key: None,
        energy: None,
        phrases: Vec::new(),
        edges: None,
        proposed_cues: Vec::new(),
        notes: Vec::new(),
        progress: TrackAnalysisProgress::Idle,
    };
    let Some(hash) = db.primary_audio_hash(track_id)? else {
        return Ok(analysis);
    };
    analysis.analysed = all_cached(db, &hash, &current_keys())?;
    analysis.key = db.key_auto(&hash)?.map(|reading| AnalysedKey {
        key: crate::track_key(reading.key),
        tuning_cents: reading.tuning_cents,
        tuning_hint: tuning_hint(reading.tuning_cents),
        source: estimated(reading.confidence),
    });
    let bar_start = |bar: usize| {
        grid.as_ref()
            .and_then(|effective| effective.grid.bar_start_s(bar))
    };
    analysis.energy = db.energy_auto(&hash)?.map(|(profile, confidence)| {
        let traits = profile.traits;
        AnalysedEnergy {
            bar_starts_s: (0..profile.curve.len()).map_while(bar_start).collect(),
            curve: profile.curve,
            traits: AnalysedTraits {
                energy: traits.energy,
                danceability: traits.danceability,
                warmth: traits.warmth,
                vocal_presence: traits.vocal_presence,
                groove: traits.groove,
            },
            crest_low_db: profile.crest.low_db,
            crest_mid_db: profile.crest.mid_db,
            confidence,
        }
    });
    analysis.phrases = db
        .phrases_auto(&hash)?
        .into_iter()
        .filter_map(|phrase| {
            Some(AnalysedPhrase {
                start_bar: u32::try_from(phrase.start_bar).ok()?,
                bar_count: u32::try_from(phrase.bar_count).ok()?,
                role: role_name(phrase.role),
                label: phrase_label(phrase.role, phrase.bar_count),
                start_label: cue_time_label(bar_start(phrase.start_bar)?),
                source: estimated(phrase.confidence),
                start_s: bar_start(phrase.start_bar)?,
                end_s: bar_start(phrase.end_bar())?,
            })
        })
        .collect();
    let edges = db.phrase_edges_auto(&hash)?;
    analysis.edges = edges.map(|edges| AnalysedEdges {
        cold_vocal_intro: edges.cold_vocal_intro,
        beatless_intro: edges.beatless_intro,
        beatless_outro: edges.beatless_outro,
        sustained_bass_outro: edges.sustained_bass_outro,
    });
    analysis.proposed_cues = db
        .proposed_cues(track_id)?
        .into_iter()
        .map(|proposal| TrackCueProposal {
            id: proposal.id,
            kind: kind_name(proposal.cue.kind),
            label: proposal.label,
            position_s: proposal.cue.position_s,
            end_s: proposal.cue.end_s,
            time_label: match proposal.cue.end_s {
                Some(end_s) => span_label(proposal.cue.position_s, end_s),
                None => cue_time_label(proposal.cue.position_s),
            },
            confidence: proposal.cue.confidence,
        })
        .collect();
    analysis.notes = notes(&analysis, edges);
    Ok(analysis)
}

fn estimated(confidence: f32) -> AnalysisSource {
    AnalysisSource::Estimated {
        confidence,
        low: is_low_confidence(confidence),
    }
}

fn notes(analysis: &TrackAnalysis, edges: Option<PhraseEdges>) -> Vec<AnalysisNote> {
    let grid = analysis.grid.as_ref();
    let bar_starts = analysis
        .energy
        .as_ref()
        .map_or(&[][..], |energy| energy.bar_starts_s.as_slice());
    let outro_loop_bar = analysis
        .proposed_cues
        .iter()
        .rev()
        .find(|cue| cue.kind == CueProposalKindName::Loop)
        .and_then(|cue| bar_at(bar_starts, cue.position_s));
    let facts = NoteFacts {
        grid_needs_check: grid
            .is_some_and(|grid| matches!(grid.source, AnalysisSource::Estimated { low: true, .. })),
        tempo_drift_bpm: grid
            .and_then(|grid| tempo_drift_bpm(&grid.beats_s, grid.first_downbeat as usize)),
        edges,
        outro_loop_bar,
    };
    analysis_notes(&facts)
        .into_iter()
        .map(|note| AnalysisNote {
            text: note.text,
            warning: note.warning,
        })
        .collect()
}

fn role_name(role: SectionRole) -> PhraseRoleName {
    match role {
        SectionRole::Intro => PhraseRoleName::Intro,
        SectionRole::Buildup => PhraseRoleName::Buildup,
        SectionRole::Drop => PhraseRoleName::Drop,
        SectionRole::Breakdown => PhraseRoleName::Breakdown,
        SectionRole::Cooldown => PhraseRoleName::Cooldown,
        SectionRole::Outro => PhraseRoleName::Outro,
    }
}

fn kind_name(kind: CueProposalKind) -> CueProposalKindName {
    match kind {
        CueProposalKind::MixIn => CueProposalKindName::MixIn,
        CueProposalKind::GrooveIn => CueProposalKindName::GrooveIn,
        CueProposalKind::Breakdown => CueProposalKindName::Breakdown,
        CueProposalKind::Buildup => CueProposalKindName::Buildup,
        CueProposalKind::Drop => CueProposalKindName::Drop,
        CueProposalKind::MixOut => CueProposalKindName::MixOut,
        CueProposalKind::Loop => CueProposalKindName::Loop,
    }
}

impl LibraryCore {
    /// Records where an analysis job is, or that it is between tracks. True when that changed.
    pub(crate) fn set_analysis_step(&self, job_id: i64, step: Option<AnalysisStep>) -> bool {
        let mut steps = self
            .analysis_steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let previous = match step {
            Some(step) => steps.insert(job_id, step),
            None => steps.remove(&job_id),
        };
        previous != step
    }

    pub(crate) fn analysis_step(&self, job_id: i64) -> Option<AnalysisStep> {
        self.analysis_steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&job_id)
            .copied()
    }

    pub(crate) fn data_folder(&self) -> Option<PathBuf> {
        self.data_folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
