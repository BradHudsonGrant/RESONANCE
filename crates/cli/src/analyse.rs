use std::fmt;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use resonance_api::analysis::{LibraryAnalyser, LibraryAnalysisError};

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

pub fn run(data_folder: Option<&Path>) -> Result<(), AnalyseCommandError> {
    let data_folder = library_file::data_folder(data_folder).map_err(AnalyseCommandError::Open)?;
    let database = library_file::open(&data_folder).map_err(AnalyseCommandError::Open)?;
    let library = Mutex::new(database);
    let mut analyser = LibraryAnalyser::open(&data_folder).map_err(AnalyseCommandError::Analyse)?;
    let started = Instant::now();
    let report = analyser
        .analyse_library(
            &library,
            None,
            &AtomicBool::new(false),
            |report, total, _step| {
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
    Ok(())
}
