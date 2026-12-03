use std::path::{Path, PathBuf};
use std::process::ExitCode;

use resonance_core::analysis::{AnalysisKey, AnalysisRun, AnalysisStatus, BeatGrid, KeyReading};
use resonance_core::bar_summary::{
    AudioTraits, BarSummary, EnergyProfile, MasteringCrest, SectionRole,
};
use resonance_core::identity::ContentHash;
use resonance_core::key::Key;
use resonance_core::phrase::{
    self, CueProposalKind, Phrase, PhraseEdges, PhraseResult, ProposedCue,
};
use resonance_db::{Database, DbError, FILE_NAME};

const BPM: f64 = 124.0;
const BEATS_PER_BAR: usize = 4;

/// How sure the made-up analysis is: `strong` passes every check, `weak` is a guess the app
/// should flag.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Strength {
    Strong,
    Weak,
}

/// Writes made-up analysis results for chosen recordings in a library, so the browser tests can
/// show analysis on generated fixtures without fetching the beat model. Each argument after the
/// data folder is the end of a file's path and `=strong` or `=weak`. The results are filed under
/// an analyser version no real analyser has, so a real pass analyses the files again.
fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(data_folder) = args.next().map(PathBuf::from) else {
        eprintln!("Give the data folder: analysis-results <data-folder> <path-end>=strong|weak...");
        return ExitCode::from(2);
    };
    let mut wanted = Vec::new();
    for arg in args {
        let strength = match arg.rsplit_once('=') {
            Some((end, "strong")) => (end.to_owned(), Strength::Strong),
            Some((end, "weak")) => (end.to_owned(), Strength::Weak),
            _ => {
                eprintln!("{arg} needs to end in =strong or =weak");
                return ExitCode::from(2);
            }
        };
        wanted.push(strength);
    }
    match fill(&data_folder, &wanted) {
        Ok(count) => {
            println!("Analysis written for {count} recordings.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn fill(data_folder: &Path, wanted: &[(String, Strength)]) -> Result<usize, String> {
    let key = "8A".parse::<Key>().map_err(|error| error.to_string())?;
    let mut database =
        Database::open(&data_folder.join(FILE_NAME)).map_err(|error| error.to_string())?;
    let mut count = 0;
    let candidates = database
        .analysis_candidates(None)
        .map_err(|error| error.to_string())?;
    for candidate in candidates {
        let Some((_, strength)) = wanted
            .iter()
            .find(|(end, _)| candidate.path.ends_with(end.as_str()))
        else {
            continue;
        };
        let seconds = database
            .track_by_id(candidate.track_id)
            .map_err(|error| error.to_string())?
            .and_then(|track| track.file.audio)
            .map_or(0.0, |audio| audio.duration_ms as f64 / 1000.0);
        store(
            &mut database,
            &candidate.audio_hash,
            key,
            seconds,
            *strength,
        )
        .map_err(|error| error.to_string())?;
        count += 1;
    }
    Ok(count)
}

fn store(
    database: &mut Database,
    hash: &ContentHash,
    key: Key,
    seconds: f64,
    strength: Strength,
) -> Result<(), DbError> {
    let beat_s = 60.0 / BPM;
    let beats = ((seconds / beat_s).floor() as usize).max(2 * BEATS_PER_BAR);
    let bars = beats / BEATS_PER_BAR;
    let grid = BeatGrid {
        bpm: BPM,
        beats_s: (0..beats).map(|beat| beat as f64 * beat_s).collect(),
        first_downbeat: 0,
    };
    let bar_s = |bar: usize| bar as f64 * BEATS_PER_BAR as f64 * beat_s;
    let (grid_confidence, confidence) = match strength {
        Strength::Strong => (0.92, 0.85),
        Strength::Weak => (0.4, 0.3),
    };
    database.store_beat_grid_auto(hash, &grid, grid_confidence)?;
    database.store_key_auto(
        hash,
        &KeyReading {
            key,
            tuning_cents: 15.0,
            confidence,
        },
    )?;
    database.store_energy_auto(
        hash,
        &EnergyProfile {
            curve: (0..bars)
                .map(|bar| (40 + bar * 200 / bars.max(1)) as u8)
                .collect(),
            traits: AudioTraits {
                danceability: 0.82,
                energy: 0.64,
                warmth: 0.41,
                vocal_presence: 0.12,
                groove: 0.73,
            },
            crest: MasteringCrest {
                low_db: 9.5,
                mid_db: 12.0,
            },
        },
        grid_confidence,
    )?;
    let intro = (bars / 4).max(1);
    let outro = (bars / 4).max(1);
    let drop = bars.saturating_sub(intro + outro).max(1);
    let phrase = |start_bar, bar_count, role| Phrase {
        start_bar,
        bar_count,
        role,
        confidence,
    };
    let cue = |kind, bar: usize, end_bar: Option<usize>| ProposedCue {
        kind,
        position_s: bar_s(bar),
        end_s: end_bar.map(bar_s),
        confidence,
    };
    let loop_bar = intro + drop;
    database.store_phrases_auto(
        hash,
        &PhraseResult {
            bars: vec![BarSummary::EMPTY; bars],
            phrases: vec![
                phrase(0, intro, SectionRole::Intro),
                phrase(intro, drop, SectionRole::Drop),
                phrase(intro + drop, outro, SectionRole::Outro),
            ],
            edges: PhraseEdges {
                cold_vocal_intro: false,
                beatless_intro: true,
                beatless_outro: true,
                sustained_bass_outro: true,
            },
            cues: vec![
                cue(CueProposalKind::MixIn, 0, None),
                cue(CueProposalKind::Drop, intro, None),
                cue(CueProposalKind::Loop, loop_bar, Some(loop_bar + 1)),
            ],
        },
    )?;
    database.record_analysis_run(
        hash,
        &AnalysisRun {
            key: AnalysisKey {
                analyser: phrase::ANALYSER_NAME.to_owned(),
                version: "fixture".to_owned(),
                param_hash: [0; 32],
            },
            status: AnalysisStatus::Done,
            confidence: Some(confidence),
            completed_ns: 0,
        },
    )
}
