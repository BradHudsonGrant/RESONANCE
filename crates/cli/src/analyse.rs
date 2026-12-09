use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use resonance_api::analysis::{AnalysisPace, LibraryAnalyser, LibraryAnalysisError};
use resonance_core::analysis_stage::{AnalysisStage, AnalysisUpdate};

use crate::library_file::{self, OpenError};

#[derive(Debug)]
pub enum AnalyseCommandError {
    Open(OpenError),
    Analyse(LibraryAnalysisError),
}

impl fmt::Display for AnalyseCommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(source) => source.fmt(f),
            Self::Analyse(source) => source.fmt(f),
        }
    }
}

impl std::error::Error for AnalyseCommandError {}

pub fn run(data_folder: Option<&Path>, workers: Option<usize>) -> Result<(), AnalyseCommandError> {
    let data_folder = library_file::data_folder(data_folder).map_err(AnalyseCommandError::Open)?;
    let database = library_file::open(&data_folder).map_err(AnalyseCommandError::Open)?;
    let library = Mutex::new(database);
    let analyser = LibraryAnalyser::open(&data_folder).map_err(AnalyseCommandError::Analyse)?;
    for skipped in analyser.skipped() {
        println!("{} skipped: {}", skipped.target.name(), skipped.reason);
    }
    println!("Beat model on {}", analyser.target().name());
    let pace = workers.map_or(AnalysisPace::Spare, AnalysisPace::Fixed);
    let started = Instant::now();
    // Each stage runs until the track reaches the next one or is finished. With several tracks
    // at once, a stage's time is the sum over the tracks.
    let mut stage_time = [Duration::ZERO; AnalysisStage::ORDER.len()];
    let mut current: HashMap<i64, (usize, Instant)> = HashMap::new();
    let report = analyser
        .analyse_library(
            &library,
            None,
            &Mutex::default(),
            &AtomicBool::new(false),
            pace,
            |report, total, update| {
                let now = Instant::now();
                let (track_id, reached) = match update {
                    AnalysisUpdate::Between => return Ok(()),
                    AnalysisUpdate::Reached(step) => (step.track_id, Some(step.stage)),
                    AnalysisUpdate::Finished { track_id } => (track_id, None),
                };
                if let Some((index, since)) = current.remove(&track_id) {
                    stage_time[index] += now - since;
                }
                if let Some(index) =
                    reached.and_then(|stage| AnalysisStage::ORDER.iter().position(|s| *s == stage))
                {
                    current.insert(track_id, (index, now));
                }
                eprint!("\rAnalysed {} of {total}", report.done());
                Ok(())
            },
        )
        .map_err(AnalyseCommandError::Analyse)?;
    eprintln!();
    let Ok(report) = report else {
        return Ok(());
    };
    let seconds = started.elapsed().as_secs_f64();
    let per_recording = if report.analysed > 0 {
        format!(", {:.2} s a recording", seconds / report.analysed as f64)
    } else {
        String::new()
    };
    println!(
        "Analysed {} recordings in {seconds:.1} s{per_recording}: {} without a beat grid, {} \
         already analysed, {} unreadable",
        report.analysed, report.no_grid, report.cached, report.unreadable
    );
    if report.analysed > 0 {
        let stages: Vec<String> = AnalysisStage::ORDER
            .iter()
            .zip(stage_time)
            .map(|(stage, time)| format!("{} {:.1} s", stage.label(), time.as_secs_f64()))
            .collect();
        println!("By stage: {}", stages.join(", "));
    }
    Ok(())
}
