//! Analysis through the command layer: a scanned library is analysed as a job, every result is
//! read back through `track_analysis`, proposals are accepted and dismissed, and a second pass
//! finds everything cached.

use std::f64::consts::TAU;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

use resonance_analysis::beats;
use resonance_analysis::registry::ModelRegistry;
use resonance_api::Api;
use resonance_api::analysis::{AnalysisPace, AnalysisReport, LibraryAnalyser};
use resonance_api::command::{
    ActivityJobStatus, ActivitySnapshot, AnalysisSource, CueProposalKindName, PhraseRoleName,
    Request, Response, TrackAnalysis, TrackAnalysisProgress, TrackFilterPill, TrackQuery,
};
use resonance_db::Database;
use resonance_fixtures::signal::{ClickTrack, Signal};

const RATE: u32 = 44_100;
const BPM: f64 = 128.0;
const LEAD_S: f64 = 0.5;

fn snapshot(api: &Api) -> ActivitySnapshot {
    match api.handle(Request::JobsSnapshot).expect("snapshot") {
        Response::JobsSnapshot(snapshot) => snapshot,
        other => panic!("expected JobsSnapshot, got {other:?}"),
    }
}

fn wait_for_finished(api: &Api, kind: &str, count: usize, timeout: Duration) -> ActivitySnapshot {
    let started = Instant::now();
    loop {
        let snap = snapshot(api);
        let finished = snap
            .recent
            .iter()
            .filter(|job| job.kind == kind && job.status != ActivityJobStatus::Running)
            .count();
        if snap.active.is_empty() && finished >= count {
            return snap;
        }
        assert!(
            started.elapsed() < timeout,
            "{kind} did not finish within {timeout:?}: {snap:?}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn track_ids(api: &Api) -> Vec<(i64, String)> {
    match api
        .handle(Request::Tracks {
            offset: 0,
            limit: 10,
            query: None,
        })
        .expect("tracks")
    {
        Response::Tracks(page) => page
            .tracks
            .into_iter()
            .map(|track| (track.id, track.title))
            .collect(),
        other => panic!("expected Tracks, got {other:?}"),
    }
}

fn analysis(api: &Api, track_id: i64) -> TrackAnalysis {
    match api
        .handle(Request::TrackAnalysis { track_id })
        .expect("track analysis")
    {
        Response::TrackAnalysis(analysis) => analysis,
        other => panic!("expected TrackAnalysis, got {other:?}"),
    }
}

/// A made-up club track at 128 BPM: 16 bars of kick and hats, a 16-bar drop with bass and an
/// A minor pad, 8 bars of pad alone, a second 16-bar drop and 8 bars of kick and hats.
fn club_track() -> Signal {
    let beat_s = 60.0 / BPM;
    let bars = 64;
    let seconds = LEAD_S + bars as f64 * 4.0 * beat_s + 1.0;
    let mut samples = vec![0.0f64; (seconds * f64::from(RATE)) as usize];
    let rate = f64::from(RATE);
    let mut noise = 7u64;
    let mut add =
        |samples: &mut Vec<f64>, at_s: f64, length_s: f64, sample: &dyn Fn(f64, f64) -> f64| {
            let start = (at_s * rate).round() as usize;
            for n in 0..(length_s * rate) as usize {
                noise = noise
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let white = (noise >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
                if let Some(out) = samples.get_mut(start + n) {
                    *out += sample(n as f64 / rate, white);
                }
            }
        };
    let beat_at = |bar: usize, beat: f64| LEAD_S + (bar as f64 * 4.0 + beat) * beat_s;
    // A kick sweeping from 150 Hz to 50 Hz, with a 2 ms beater click at 3 kHz.
    let kick = |t: f64, _: f64| {
        let phase = TAU * (50.0 * t + 100.0 * 0.03 * (1.0 - (-t / 0.03).exp()));
        let click = if t < 0.002 {
            0.3 * (TAU * 3_000.0 * t).sin()
        } else {
            0.0
        };
        0.8 * (-t / 0.07).exp() * phase.sin() + click
    };
    let hat = |t: f64, white: f64| 0.2 * (-t / 0.008).exp() * white * (TAU * 8_000.0 * t).sin();
    let half_beat = beat_s / 2.0;
    let bass = move |t: f64, _: f64| {
        let fade = (t / 0.005).min((half_beat - t) / 0.005).clamp(0.0, 1.0);
        0.25 * fade * (TAU * 55.0 * t).sin()
    };
    let bar_s = 4.0 * beat_s;
    let pad = move |t: f64, _: f64| {
        let fade = (t / 0.01).min((bar_s - t) / 0.01).clamp(0.0, 1.0);
        [220.0, 261.63, 329.63, 440.0]
            .iter()
            .map(|hz| (TAU * hz * t).sin() + 0.3 * (TAU * 2.0 * hz * t).sin())
            .sum::<f64>()
            * 0.05
            * fade
    };
    for bar in 0..bars {
        let drums = !(40..48).contains(&bar);
        let drop = (16..32).contains(&bar) || (48..56).contains(&bar);
        let pads = (16..56).contains(&bar);
        for beat in 0..4 {
            let at = beat_at(bar, f64::from(beat));
            if drums {
                add(&mut samples, at, 0.3, &kick);
                add(&mut samples, at + half_beat, 0.03, &hat);
            }
            if drop {
                add(&mut samples, at + half_beat, half_beat, &bass);
            }
        }
        if pads {
            add(&mut samples, beat_at(bar, 0.0), bar_s, &pad);
        }
    }
    Signal {
        sample_rate: RATE,
        channels: 1,
        samples: samples.iter().map(|sample| *sample as f32).collect(),
    }
}

fn library_with_tracks(name: &str) -> (PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    let music = root.join("Crate");
    let data = root.join("data");
    fs::create_dir_all(&music).expect("music folder");
    fs::create_dir_all(&data).expect("data folder");
    club_track()
        .write_wav(&music.join("club.wav"))
        .expect("club track");
    Signal::tone(440.0, 4.0, -12.0, RATE)
        .write_wav(&music.join("tone.wav"))
        .expect("tone");
    (music, data)
}

fn scanned_api(music: &Path, data: &Path) -> Api {
    let api = Api::new_silent(Database::open(&data.join("library.db")).expect("library"))
        .with_data_folder(data.to_path_buf());
    api.handle(Request::Scan {
        folder: music.to_string_lossy().into_owned(),
    })
    .expect("scan");
    wait_for_finished(&api, "identify_library", 1, Duration::from_secs(30));
    api
}

#[test]
fn an_unanalysed_track_reads_back_empty_and_has_no_proposals_to_accept() {
    let (music, data) = library_with_tracks("api_analysis_unanalysed");
    let api = scanned_api(&music, &data);
    for (track_id, _) in track_ids(&api) {
        let empty = analysis(&api, track_id);
        assert!(!empty.analysed);
        assert_eq!(empty.grid, None);
        assert_eq!(empty.key, None);
        assert_eq!(empty.energy, None);
        assert!(empty.phrases.is_empty() && empty.proposed_cues.is_empty());
        assert_eq!(empty.progress, TrackAnalysisProgress::Idle);
        assert!(
            api.handle(Request::AcceptProposedCue {
                track_id,
                proposal_id: 1,
            })
            .is_err()
        );
        assert!(
            api.handle(Request::DismissProposedCue {
                track_id,
                proposal_id: 1,
            })
            .is_err()
        );
    }
}

#[test]
fn analysis_without_a_data_folder_fails_and_says_why() {
    let api = Api::new_silent(Database::open_in_memory().expect("library"));
    api.handle(Request::Analyse {
        track_ids: Vec::new(),
    })
    .expect("queued");
    let snap = wait_for_finished(&api, "analyse_library", 1, Duration::from_secs(10));
    let job = snap
        .recent
        .iter()
        .find(|job| job.kind == "analyse_library")
        .expect("the job");
    assert_eq!(job.status, ActivityJobStatus::Failed);
    assert!(
        job.error_message
            .as_deref()
            .is_some_and(|message| message.contains("data folder")),
        "{job:?}"
    );
}

#[test]
#[ignore = "needs the Beat This! ONNX file"]
fn the_library_is_analysed_as_a_job_read_back_and_cached() {
    let (music, data) = library_with_tracks("api_analysis_job");
    let weights = PathBuf::from(std::env::var("RESONANCE_BEAT_THIS_ONNX").expect("weights path"));
    ModelRegistry::new(&data, vec![beats::model_spec()], false)
        .install(beats::MODEL_ID, File::open(&weights).expect("weights open"))
        .expect("weights installed");
    let api = scanned_api(&music, &data);

    api.handle(Request::Analyse {
        track_ids: Vec::new(),
    })
    .expect("queued");
    let mut stages = Vec::new();
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(600) {
        let snap = snapshot(&api);
        let Some(job) = snap.active.iter().find(|job| job.kind == "analyse_library") else {
            break;
        };
        if let Some(step) = &job.step {
            assert!((0.0..1.0).contains(&step.fraction), "{step:?}");
            if stages.last() != Some(&step.label) {
                let progress = analysis(&api, step.track_id).progress;
                assert!(
                    matches!(&progress, TrackAnalysisProgress::Analysing { .. }),
                    "{progress:?}"
                );
                stages.push(step.label.clone());
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert!(stages.contains(&"Finding beats".to_owned()), "{stages:?}");
    let snap = wait_for_finished(&api, "analyse_library", 1, Duration::from_secs(600));
    let job = snap
        .recent
        .iter()
        .find(|job| job.kind == "analyse_library")
        .expect("the job");
    assert_eq!(job.status, ActivityJobStatus::Completed, "{job:?}");
    assert_eq!((job.done_items, job.total_items), (2, Some(2)));

    let tracks = track_ids(&api);
    let id_of = |title: &str| {
        tracks
            .iter()
            .find(|(_, found)| found == title)
            .map(|(id, _)| *id)
            .expect("track")
    };

    let club = analysis(&api, id_of("club"));
    assert!(club.analysed);
    assert_eq!(club.progress, TrackAnalysisProgress::Idle);
    let grid = club.grid.as_ref().expect("a grid");
    assert!((grid.bpm - BPM).abs() <= 0.1, "{}", grid.bpm);
    assert!(
        matches!(grid.source, AnalysisSource::Estimated { confidence, .. } if confidence > 0.5)
    );
    let key = club.key.as_ref().expect("a key");
    assert_eq!(key.key.camelot, "8A");
    assert!(club.notes.len() <= 3, "{:?}", club.notes);
    assert!(
        club.phrases
            .iter()
            .all(|phrase| phrase.label.ends_with(&format!(" {}", phrase.bar_count)))
    );
    let energy = club.energy.as_ref().expect("energy");
    assert_eq!(energy.curve.len(), 64);
    assert_eq!(energy.bar_starts_s.len(), energy.curve.len());
    assert!(
        (energy.bar_starts_s[16] - (LEAD_S + 64.0 * 60.0 / BPM)).abs() < 0.02,
        "first downbeat {} at {:?}, bars {:?}, phrases {:?}",
        grid.first_downbeat,
        grid.beats_s.get(..6),
        &energy.bar_starts_s[..energy.bar_starts_s.len().min(18)],
        club.phrases
    );
    let roles: Vec<PhraseRoleName> = club.phrases.iter().map(|phrase| phrase.role).collect();
    assert!(roles.contains(&PhraseRoleName::Drop), "{roles:?}");
    let covered: u32 = club.phrases.iter().map(|phrase| phrase.bar_count).sum();
    assert_eq!(covered, 64);
    assert!(
        club.phrases
            .windows(2)
            .all(|pair| pair[0].end_s == pair[1].start_s)
    );
    assert!(club.edges.is_some());
    let drop = club
        .proposed_cues
        .iter()
        .find(|cue| cue.kind == CueProposalKindName::Drop)
        .expect("a drop proposed")
        .clone();
    assert_eq!(drop.label, "Drop 1");
    assert!(drop.time_label.starts_with("0:"), "{}", drop.time_label);

    // The table and its pills see the same analysis.
    let listed = |pill| match api
        .handle(Request::Tracks {
            offset: 0,
            limit: 10,
            query: Some(TrackQuery {
                pill: Some(pill),
                ..TrackQuery::default()
            }),
        })
        .expect("tracks")
    {
        Response::Tracks(page) => page.tracks,
        other => panic!("expected Tracks, got {other:?}"),
    };
    let analysed = listed(TrackFilterPill::Analysed);
    assert_eq!(analysed.len(), 2);
    assert!(listed(TrackFilterPill::Unanalysed).is_empty());
    let club_row = analysed
        .iter()
        .find(|track| track.title == "club")
        .expect("club listed");
    assert!(club_row.analysed);
    assert!(
        club_row
            .energy_level
            .is_some_and(|level| (1..=5).contains(&level))
    );

    // A steady sine has no beats, so any grid found on it says it is a weak guess.
    let tone = analysis(&api, id_of("tone"));
    assert!(tone.analysed);
    assert!(tone.grid.as_ref().is_none_or(|grid| matches!(
        grid.source,
        AnalysisSource::Estimated { confidence, low: true } if confidence < 0.5
    )));
    if tone.grid.is_some() {
        assert_eq!(
            tone.notes
                .first()
                .map(|note| (note.text.as_str(), note.warning)),
            Some(("Low grid confidence, check the grid", true))
        );
    }

    let club_id = id_of("club");
    let accepted = match api
        .handle(Request::AcceptProposedCue {
            track_id: club_id,
            proposal_id: drop.id,
        })
        .expect("accepted")
    {
        Response::AcceptProposedCue(analysis) => analysis,
        other => panic!("expected AcceptProposedCue, got {other:?}"),
    };
    assert!(accepted.proposed_cues.iter().all(|cue| cue.id != drop.id));
    let other = accepted.proposed_cues[0].clone();
    let dismissed = match api
        .handle(Request::DismissProposedCue {
            track_id: club_id,
            proposal_id: other.id,
        })
        .expect("dismissed")
    {
        Response::DismissProposedCue(analysis) => analysis,
        other => panic!("expected DismissProposedCue, got {other:?}"),
    };
    assert!(dismissed.proposed_cues.iter().all(|cue| cue.id != other.id));
    // A cue covers every proposal on its spot, so a proposal sharing a downbeat with the
    // accepted or dismissed one goes with it.
    let settled = [drop.position_s, other.position_s];
    let expected: Vec<i64> = club
        .proposed_cues
        .iter()
        .filter(|cue| settled.iter().all(|at| (cue.position_s - at).abs() > 0.005))
        .map(|cue| cue.id)
        .collect();
    let left: Vec<i64> = dismissed.proposed_cues.iter().map(|cue| cue.id).collect();
    assert_eq!(left, expected);

    // A second pass, on its own connection, finds both recordings analysed already.
    let library = Mutex::new(Database::open(&data.join("library.db")).expect("library"));
    let report = LibraryAnalyser::open(&data)
        .expect("analyser")
        .analyse_library(
            &library,
            None,
            &Mutex::default(),
            &AtomicBool::new(false),
            AnalysisPace::Spare,
            |_, _, _| Ok(()),
        )
        .expect("second pass")
        .expect("not interrupted");
    assert_eq!(
        report,
        AnalysisReport {
            analysed: 0,
            cached: 2,
            unreadable: 0,
            no_grid: 0,
        }
    );
    assert_eq!(
        analysis(&api, club_id).proposed_cues,
        dismissed.proposed_cues
    );
}

#[test]
#[ignore = "needs the Beat This! ONNX file"]
fn several_tracks_at_once_give_the_same_results_as_one_at_a_time() {
    let weights = PathBuf::from(std::env::var("RESONANCE_BEAT_THIS_ONNX").expect("weights path"));
    let analysed = |name: &str, workers: usize| {
        let (music, data) = library_with_tracks(name);
        for (index, tempo) in [120.0, 124.0, 132.0].into_iter().enumerate() {
            ClickTrack::at_tempo(tempo, 64, RATE)
                .signal
                .write_wav(&music.join(format!("clicks {index}.wav")))
                .expect("clicks");
        }
        ModelRegistry::new(&data, vec![beats::model_spec()], false)
            .install(beats::MODEL_ID, File::open(&weights).expect("weights open"))
            .expect("weights installed");
        let api = scanned_api(&music, &data);
        let library = Mutex::new(Database::open(&data.join("library.db")).expect("library"));
        let report = LibraryAnalyser::open(&data)
            .expect("analyser")
            .analyse_library(
                &library,
                None,
                &Mutex::default(),
                &AtomicBool::new(false),
                AnalysisPace::Fixed(workers),
                |_, _, _| Ok(()),
            )
            .expect("pass")
            .expect("not interrupted");
        let mut results: Vec<(String, TrackAnalysis)> = track_ids(&api)
            .into_iter()
            .map(|(track_id, title)| {
                // Row ids follow the order tracks finish in, which several workers change.
                let mut found = analysis(&api, track_id);
                found.track_id = 0;
                for cue in &mut found.proposed_cues {
                    cue.id = 0;
                }
                (title, found)
            })
            .collect();
        results.sort_by(|a, b| a.0.cmp(&b.0));
        (report, results)
    };
    let (one_report, one) = analysed("api_analysis_one_worker", 1);
    let (three_report, three) = analysed("api_analysis_three_workers", 3);
    assert_eq!(one_report.analysed, 5);
    assert_eq!(three_report, one_report);
    assert_eq!(three.len(), 5);
    assert!(three.iter().all(|(_, found)| found.analysed));
    assert_eq!(three, one);
}
