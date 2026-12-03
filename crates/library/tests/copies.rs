use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};

use lofty::config::WriteOptions;
use lofty::prelude::{Accessor, AudioFile, TaggedFileExt};
use lofty::tag::{Tag, TagType};
use resonance_core::duplicates::{PairKind, VersionEvidence, shared_segment};
use resonance_core::journal::{OperationKind, OperationState};
use resonance_core::library::TagField;
use resonance_core::replace::CueKind;
use resonance_db::Database;
use resonance_fixtures::signal::Signal;
use resonance_library::copies::{CopiesError, TrackCopies, find_copies, keep_copy};
use resonance_library::identity::identify_pending;
use resonance_library::journal::{Step, begin, byte_hash_hex, recover, run_step, undo};
use resonance_library::scan::scan;

fn test_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("test folder created");
    folder
}

/// A melody that never repeats: a new chord every quarter second, picked by a seeded generator,
/// so a fingerprint only lines up with itself at one offset.
fn song(seconds: f64, sample_rate: u32, seed: u32) -> Signal {
    let frames = (seconds * f64::from(sample_rate)).round() as usize;
    let step = sample_rate as usize / 4;
    let mut state = seed | 1;
    let mut chords = Vec::with_capacity(frames / step + 1);
    for _ in 0..=frames / step {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let root = 110.0 * 2f64.powf(f64::from(state % 36) / 12.0);
        let third = 2f64.powf(f64::from(3 + (state >> 8) % 2) / 12.0);
        chords.push((root, root * third, root * 1.498_307));
    }
    let samples = (0..frames)
        .map(|frame| {
            let (a, b, c) = chords[frame / step];
            let t = frame as f64 / f64::from(sample_rate);
            let envelope = 0.25 + 0.15 * (-(((frame % step) as f64) / step as f64) * 4.0).exp();
            (envelope
                * ((TAU * a * t).sin() * 0.5
                    + (TAU * b * t).sin() * 0.3
                    + (TAU * c * t).sin() * 0.2)) as f32
        })
        .collect();
    Signal {
        sample_rate,
        channels: 1,
        samples,
    }
}

/// Another encode of the same master: encoder delay and a little quantisation noise, so the
/// bytes and the decoded audio differ while the recording is the same.
fn reencoded(signal: &Signal) -> Signal {
    let pad = signal.sample_rate as usize / 25;
    let mut samples = vec![0.0_f32; pad];
    for (index, &sample) in signal.samples.iter().enumerate() {
        let noise = (((index as u32).wrapping_mul(0x9e37_79b9) >> 24) as f32 / 255.0 - 0.5) * 0.002;
        samples.push((sample * 0.985 + noise).clamp(-0.99, 0.99));
    }
    Signal { samples, ..*signal }
}

fn slice(signal: &Signal, from_s: f64, to_s: f64) -> Signal {
    let rate = f64::from(signal.sample_rate);
    Signal {
        samples: signal.samples[(from_s * rate) as usize..(to_s * rate) as usize].to_vec(),
        ..*signal
    }
}

fn tag(path: &Path, title: &str, artist: &str) {
    let mut tagged = lofty::read_from_path(path).expect("file opens for tagging");
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(Tag::new(TagType::Id3v2));
    }
    let tag = tagged.primary_tag_mut().expect("tag");
    tag.set_title(title.to_owned());
    tag.set_artist(artist.to_owned());
    tagged
        .save_to_path(path, WriteOptions::default())
        .expect("tags saved");
}

fn library(folder: &Path) -> Database {
    let mut database = Database::open_in_memory().expect("database");
    scan(&mut database, folder, &[]).expect("scan");
    identify_pending(&mut database).expect("identify");
    database
}

fn track_of(database: &Database, file_name: &str) -> i64 {
    database
        .tracks()
        .expect("tracks")
        .into_iter()
        .find(|track| track.file.path.ends_with(file_name))
        .unwrap_or_else(|| panic!("{file_name} scanned"))
        .track_id
}

fn kind_of(found: &TrackCopies, file_name: &str) -> PairKind {
    found
        .copies
        .iter()
        .chain(&found.versions)
        .find(|related| related.file.path.ends_with(file_name))
        .unwrap_or_else(|| panic!("{file_name} related: {found:#?}"))
        .kind
}

#[test]
fn copies_sort_into_byte_identical_audio_identical_and_another_encode() {
    let folder = test_folder("copies-tiers");
    let master = song(40.0, 22_050, 7);
    let wav = folder.join("First Light.wav");
    master.write_wav(&wav).expect("wav");
    tag(&wav, "First Light", "Ada Marsh");
    fs::create_dir_all(folder.join("Backup")).expect("backup folder");
    fs::copy(&wav, folder.join("Backup").join("First Light.wav")).expect("copy");
    let flac = folder.join("First Light.flac");
    master.write_flac(&flac).expect("flac");
    let other = folder.join("First Light (bounce).aiff");
    reencoded(&master).write_aiff(&other).expect("aiff");
    let unrelated = folder.join("Low Tide.wav");
    song(40.0, 22_050, 99)
        .write_wav(&unrelated)
        .expect("unrelated");

    let database = library(&folder);
    let found = find_copies(&database, track_of(&database, "Low Tide.wav")).expect("copies");
    assert!(
        found.copies.is_empty() && found.versions.is_empty(),
        "{found:#?}"
    );

    let track = database
        .tracks()
        .expect("tracks")
        .into_iter()
        .find(|track| track.file.path == "First Light.wav")
        .expect("wav scanned")
        .track_id;
    let found = find_copies(&database, track).expect("copies");
    assert_eq!(found.copies.len(), 3, "{found:#?}");
    assert!(found.versions.is_empty());
    assert_eq!(
        kind_of(&found, "Backup/First Light.wav"),
        PairKind::ByteIdentical
    );
    assert_eq!(
        kind_of(&found, "First Light.flac"),
        PairKind::AudioIdentical
    );
    assert!(
        matches!(
            kind_of(&found, "First Light (bounce).aiff"),
            PairKind::SameRecording { similarity } if similarity >= 0.88
        ),
        "{found:#?}"
    );
    assert!(found.keep_asset_id.is_some());
}

#[test]
fn a_radio_edit_and_an_extended_mix_of_one_stem_are_versions_and_never_removed() {
    let folder = test_folder("copies-versions");
    let stem = song(360.0, 22_050, 17);
    let extended = folder.join("First Light (Extended Mix).wav");
    stem.write_wav(&extended).expect("extended");
    tag(&extended, "First Light (Extended Mix)", "Ada Marsh");
    let radio = folder.join("First Light (Radio Edit).wav");
    slice(&stem, 60.0, 240.0)
        .write_wav(&radio)
        .expect("radio edit");
    tag(&radio, "First Light (Radio Edit)", "Ada Marsh");
    let longer = folder.join("First Light.wav");
    slice(&stem, 60.0, 250.0)
        .write_wav(&longer)
        .expect("longer cut");
    tag(&longer, "First Light (Radio Edit)", "Ada Marsh");

    let mut database = library(&folder);
    let radio_track = track_of(&database, "First Light (Radio Edit).wav");
    let found = find_copies(&database, radio_track).expect("copies");
    assert!(found.copies.is_empty(), "{found:#?}");
    assert_eq!(found.keep_asset_id, None);
    assert_eq!(
        kind_of(&found, "First Light (Extended Mix).wav"),
        PairKind::DifferentVersion {
            evidence: VersionEvidence::MixNames
        }
    );
    // The same title 10 s longer is a different length, so a different version.
    assert_eq!(
        kind_of(&found, "First Light.wav"),
        PairKind::DifferentVersion {
            evidence: VersionEvidence::Length
        }
    );

    // The real fingerprints share the minute both cuts hold, whatever the tags say.
    let fingerprint_of = |name: &str| {
        found
            .files
            .iter()
            .chain(&found.versions)
            .find(|related| related.file.path.ends_with(name))
            .and_then(|related| related.file.fingerprint.clone())
            .expect("fingerprinted")
    };
    let segment = shared_segment(
        &fingerprint_of("(Radio Edit).wav"),
        &fingerprint_of("(Extended Mix).wav"),
    )
    .expect("shared material");
    assert!(segment.items >= 400, "{segment:?}");

    // Keeping the extended mix in place of the radio edit is refused: a version is not a copy.
    let extended_asset = found
        .versions
        .iter()
        .find(|related| related.file.path.ends_with("(Extended Mix).wav"))
        .expect("extended mix")
        .file
        .asset_id;
    let kept = keep_copy(&mut database, radio_track, extended_asset);
    assert!(
        matches!(kept, Err(CopiesError::NotACopy { .. })),
        "{kept:?}"
    );
    assert_eq!(database.tracks().expect("tracks").len(), 3);
}

/// What a track shows that keeping a copy must carry over and undo must split again.
#[derive(Debug, PartialEq)]
struct Shown {
    favourite: bool,
    collections: Vec<i64>,
    user_tags: Vec<(TagField, String)>,
}

fn shown(database: &Database, track_id: i64) -> Option<Shown> {
    database
        .tracks()
        .expect("tracks")
        .into_iter()
        .find(|track| track.track_id == track_id)
        .map(|track| Shown {
            favourite: track.favourite,
            collections: track
                .collections
                .iter()
                .map(|collection| collection.id)
                .collect(),
            user_tags: track.user_tags,
        })
}

struct ThreeCopies {
    wav: PathBuf,
    copy: PathBuf,
    flac: PathBuf,
    dub: PathBuf,
    database: Database,
    wav_track: i64,
    copy_track: i64,
    flac_track: i64,
    warm_up: i64,
}

/// Three copies of one recording on three tracks, and a version of it. The copy is a favourite
/// in a collection with a hot cue, and the FLAC has an edited genre. The folder is named after
/// the test so two runs never share a bin entry.
fn three_copies(test: &str) -> ThreeCopies {
    let folder = test_folder(test);
    let master = song(40.0, 22_050, 23);
    let wav = folder.join("First Light.wav");
    master.write_wav(&wav).expect("wav");
    tag(&wav, "First Light", "Ada Marsh");
    let copy = folder.join("First Light copy.wav");
    fs::copy(&wav, &copy).expect("copy");
    let flac = folder.join("First Light.flac");
    master.write_flac(&flac).expect("flac");
    let dub = folder.join("First Light (Dub).wav");
    slice(&master, 5.0, 30.0).write_wav(&dub).expect("dub");
    tag(&dub, "First Light (Dub)", "Ada Marsh");

    let mut database = library(&folder);
    let wav_track = track_of(&database, "First Light.wav");
    let copy_track = track_of(&database, "First Light copy.wav");
    let flac_track = track_of(&database, "First Light.flac");
    database
        .set_track_favourite(copy_track, true)
        .expect("favourite");
    let warm_up = database
        .create_collection("Warm up")
        .expect("collection")
        .id;
    database
        .add_tracks_to_collection(warm_up, &[copy_track])
        .expect("added");
    database
        .set_user_tags(
            &[flac_track],
            &[(TagField::Genre, Some("Deep house".to_owned()))],
        )
        .expect("user tag");
    database
        .add_cue(copy_track, CueKind::Hot, 12.0)
        .expect("cue");
    ThreeCopies {
        wav,
        copy,
        flac,
        dub,
        database,
        wav_track,
        copy_track,
        flac_track,
        warm_up,
    }
}

#[test]
fn keeping_one_of_three_copies_and_undoing_splits_the_tracks_again() {
    let ThreeCopies {
        wav,
        copy,
        flac,
        dub,
        mut database,
        wav_track,
        copy_track,
        flac_track,
        warm_up,
    } = three_copies("copies-keep-undo");
    let before: Vec<Option<Shown>> = [wav_track, copy_track, flac_track]
        .iter()
        .map(|track| shown(&database, *track))
        .collect();
    let copy_hash = byte_hash_hex(&copy).expect("hash");
    let flac_hash = byte_hash_hex(&flac).expect("hash");

    let found = find_copies(&database, wav_track).expect("copies");
    assert_eq!(found.copies.len(), 2, "{found:#?}");
    assert_eq!(found.versions.len(), 1, "{found:#?}");
    let keep = found.files[0].file.asset_id;

    let kept = keep_copy(&mut database, copy_track, keep).expect("kept");
    assert_eq!(kept.track_id, wav_track);
    assert_eq!(kept.removed.len(), 2);
    let operation = kept.operation.expect("journaled");
    assert_eq!(operation.kind, OperationKind::KeepCopy);
    assert_eq!(operation.state, OperationState::Applied);
    assert_eq!(
        operation.summary,
        "Kept 1 copy of First Light and moved 2 files to the bin"
    );
    assert!(wav.is_file() && dub.is_file());
    assert!(!copy.exists() && !flac.exists());

    assert_eq!(database.tracks().expect("tracks").len(), 2);
    assert_eq!(
        shown(&database, wav_track),
        Some(Shown {
            favourite: true,
            collections: vec![warm_up],
            user_tags: vec![(TagField::Genre, "Deep house".to_owned())],
        })
    );
    assert_eq!(shown(&database, copy_track), None);
    assert_eq!(shown(&database, flac_track), None);
    let after = find_copies(&database, wav_track).expect("copies");
    assert!(after.copies.is_empty());
    assert_eq!(after.versions.len(), 1);
    assert_eq!(
        database.recent_operations(10).expect("history")[0].id,
        operation.id
    );

    let undone = undo(&mut database, operation.id).expect("undone");
    assert_eq!(undone.state, OperationState::Undone);
    assert_eq!(byte_hash_hex(&copy).expect("copy back"), copy_hash);
    assert_eq!(byte_hash_hex(&flac).expect("flac back"), flac_hash);
    assert_eq!(database.tracks().expect("tracks").len(), 4);
    let restored: Vec<Option<Shown>> = [wav_track, copy_track, flac_track]
        .iter()
        .map(|track| shown(&database, *track))
        .collect();
    assert_eq!(restored, before);
    assert_eq!(database.cues(copy_track).expect("cues").len(), 1);
    let again = find_copies(&database, wav_track).expect("copies");
    assert_eq!(again.copies.len(), 2, "{again:#?}");
    assert_eq!(again.files[0].file.asset_id, keep);
}

#[test]
fn keeping_a_copy_the_app_stopped_in_the_middle_of_is_put_back() {
    let ThreeCopies {
        copy,
        flac,
        mut database,
        wav_track,
        copy_track,
        flac_track,
        ..
    } = three_copies("copies-keep-crash");
    let before: Vec<Option<Shown>> = [wav_track, copy_track, flac_track]
        .iter()
        .map(|track| shown(&database, *track))
        .collect();
    let keep = find_copies(&database, wav_track).expect("copies").files[0]
        .file
        .asset_id;

    // Keep the copy, then put it back by hand and replay its steps up to the first file in the
    // bin, as if the app stopped there.
    let operation = keep_copy(&mut database, wav_track, keep)
        .expect("kept")
        .operation
        .expect("journaled");
    undo(&mut database, operation.id).expect("undone");
    let steps = database.operation_steps(operation.id).expect("steps");
    let plan: Vec<Step> = steps
        .iter()
        .map(|stored| serde_json::from_str(&stored.forward_json).expect("step"))
        .collect();
    let first_trash = plan
        .iter()
        .position(|step| matches!(step, Step::TrashFile { .. }))
        .expect("a file to the bin");
    let crashed = begin(
        &mut database,
        OperationKind::KeepCopy,
        &operation.summary,
        "{}",
        &plan,
    )
    .expect("journaled");
    for position in 0..=first_trash {
        run_step(
            &mut database,
            crashed,
            u32::try_from(position).expect("position"),
        )
        .expect("step runs");
    }
    assert!(!copy.exists() || !flac.exists());

    let recovered = recover(&mut database).expect("recovered");
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].state, OperationState::RolledBack);
    assert!(copy.is_file() && flac.is_file());
    let restored: Vec<Option<Shown>> = [wav_track, copy_track, flac_track]
        .iter()
        .map(|track| shown(&database, *track))
        .collect();
    assert_eq!(restored, before);
    assert!(recover(&mut database).expect("nothing left").is_empty());
}
