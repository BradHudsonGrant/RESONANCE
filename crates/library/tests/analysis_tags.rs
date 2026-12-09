use std::fs::{self, OpenOptions};
use std::io::Seek;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lofty::config::{ParseOptions, WriteOptions};
use lofty::flac::FlacFile;
use lofty::ogg::tag::VorbisComments;
use lofty::prelude::AudioFile;
use resonance_core::analysis::{AnalysisProvenance, BeatGrid, KeyReading};
use resonance_core::analysis_tags::{AnalysedValues, AnalysisTagSettings, analysis_proposals};
use resonance_core::library::TagField;
use resonance_db::Database;
use resonance_fixtures::signal::Signal;
use resonance_library::scan::scan;
use resonance_library::write_tags::{TagSave, save_tags, undo_operation};

/// A generated file under `target/test-tmp`, never one from a real library.
fn sandbox(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("music")).expect("sandbox");
    folder.join("music")
}

fn tag(path: &Path, field: TagField) -> Option<String> {
    resonance_library::file_tags::read(path)
        .expect("tags read")
        .tags
        .into_iter()
        .find(|(held, _)| *held == field)
        .map(|(_, value)| value)
}

/// A key from another app and no BPM, as many downloads arrive.
fn tag_with_a_key(path: &Path, key: &str) {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .expect("open");
    let mut flac = FlacFile::read_from(&mut file, ParseOptions::new()).expect("flac");
    let mut comments = VorbisComments::default();
    comments.push("INITIALKEY".to_owned(), key.to_owned());
    flac.set_vorbis_comments(comments);
    file.rewind().expect("rewound");
    flac.save_to(&mut file, WriteOptions::default())
        .expect("tagged");
}

#[test]
fn accepting_the_analysed_bpm_and_key_writes_them_to_the_file_and_undo_restores_it() {
    let folder = sandbox("analysis_tags_accept");
    let path = folder.join("tone.flac");
    Signal::tone(110.0, 4.0, -6.0, 44_100)
        .write_flac(&path)
        .expect("flac");
    tag_with_a_key(&path, "Dm");
    assert_eq!(tag(&path, TagField::Bpm), None);
    assert_eq!(tag(&path, TagField::Key).as_deref(), Some("Dm"));

    let mut database = Database::open_in_memory().expect("database");
    scan(&mut database, &folder, &[]).expect("scan");
    let track_id = database.tracks().expect("tracks")[0].track_id;
    let values = AnalysedValues {
        grid: Some((
            BeatGrid {
                bpm: 124.0,
                beats_s: (0..8).map(|beat| f64::from(beat) * 60.0 / 124.0).collect(),
                first_downbeat: 0,
            },
            AnalysisProvenance::Estimated { confidence: 0.9 },
        )),
        key: Some(KeyReading {
            key: "8A".parse().expect("key"),
            tuning_cents: 0.0,
            confidence: 0.8,
        }),
        energy: None,
    };
    database
        .store_analysis_proposals(&[track_id], |_, layers| {
            analysis_proposals(
                &values,
                &layers.file,
                &layers.user,
                AnalysisTagSettings::default(),
            )
        })
        .expect("proposed");
    assert_eq!(
        tag(&path, TagField::Bpm),
        None,
        "nothing is written before accept"
    );

    let database = Mutex::new(database);
    let report = save_tags(
        &database,
        &[track_id],
        &TagSave::Suggestions {
            fields: Some(&[TagField::Bpm, TagField::Key]),
            include_artwork: false,
            expected_review: None,
        },
    )
    .expect("accepted");
    assert_eq!(report.written, 1, "{:?}", report.failed);
    assert_eq!(tag(&path, TagField::Bpm).as_deref(), Some("124"));
    assert_eq!(tag(&path, TagField::Key).as_deref(), Some("8A"));

    let operation = report.operation_id.expect("journaled");
    undo_operation(&database, operation).expect("undone");
    assert_eq!(tag(&path, TagField::Bpm), None);
    assert_eq!(tag(&path, TagField::Key).as_deref(), Some("Dm"));
}
