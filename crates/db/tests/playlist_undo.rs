#![allow(
    clippy::unwrap_used,
    reason = "every function in this file is test code"
)]

use resonance_core::journal::{OperationKind, OperationState};
use resonance_core::library::{AudioFacts, AudioFormat, ScannedFile, TagField};
use resonance_core::playlist_undo::PlaylistUndoRefusal;
use resonance_core::playlists::{NodePlace, PlaylistMove};
use resonance_core::search::TrackQuery;
use resonance_db::{Database, DbError, SmartFilters, StoredOperation};

fn scanned(path: &str, title: &str) -> ScannedFile {
    ScannedFile {
        path: path.to_owned(),
        size_bytes: 5_000_000,
        modified_ns: 1_700_000_000_000_000_000,
        format: AudioFormat::Flac,
        audio: Some(AudioFacts {
            duration_ms: 300_000,
            sample_rate: Some(44_100),
            channels: Some(2),
            bit_depth: Some(16),
            bitrate_kbps: Some(900),
        }),
        tags: vec![(TagField::Title, title.to_owned())],
    }
}

/// A library of four tracks, with their ids.
fn library() -> (Database, Vec<i64>) {
    let mut db = Database::open_in_memory().unwrap();
    let source = db.source("D:\\Club").unwrap();
    let files = [
        scanned("a.flac", "Alpha"),
        scanned("b.flac", "Bravo"),
        scanned("c.flac", "Charlie"),
        scanned("d.flac", "Delta"),
    ];
    db.record_scan(source, &files).unwrap();
    let mut tracks: Vec<i64> = db
        .tracks()
        .unwrap()
        .iter()
        .map(|row| row.track_id)
        .collect();
    tracks.sort_unstable();
    (db, tracks)
}

fn newest(db: &Database) -> StoredOperation {
    db.recent_operations(1).unwrap().remove(0)
}

fn undo_newest(db: &mut Database) -> StoredOperation {
    let id = db
        .recent_operations(50)
        .unwrap()
        .into_iter()
        .find(|operation| operation.state == OperationState::Applied)
        .unwrap()
        .id;
    db.undo_playlist_edit(id).unwrap()
}

fn order(db: &Database, playlist_id: i64) -> Vec<i64> {
    let query = TrackQuery {
        playlist_id: Some(playlist_id),
        ..TrackQuery::default()
    };
    let mut rows = db.query_tracks_page(&query, 0, 100).unwrap();
    rows.sort_by_key(|row| row.playlist_position);
    rows.into_iter().map(|row| row.track_id).collect()
}

fn sidebar(db: &Database) -> Vec<(String, u32)> {
    db.playlists()
        .unwrap()
        .into_iter()
        .map(|playlist| (playlist.name, playlist.depth))
        .collect()
}

#[test]
fn adding_removing_and_reordering_tracks_each_undo_in_place() {
    let (mut db, t) = library();
    let warm = db.create_playlist("Warm up", None).unwrap();
    db.add_tracks_to_playlist(warm.id, &[t[0], t[1], t[2], t[3]])
        .unwrap();
    let added = newest(&db);
    assert_eq!(added.kind, OperationKind::EditPlaylists);
    assert_eq!(added.state, OperationState::Applied);
    assert_eq!(added.summary, "Added 4 tracks to Warm up");

    db.remove_tracks_from_playlist(warm.id, &[t[1]]).unwrap();
    assert_eq!(newest(&db).summary, "Removed 1 track from Warm up");
    assert_eq!(order(&db, warm.id), [t[0], t[2], t[3]]);
    let undone = undo_newest(&mut db);
    assert_eq!(undone.state, OperationState::Undone);
    assert_eq!(
        refusal(db.undo_playlist_edit(undone.id)),
        PlaylistUndoRefusal::NotApplied
    );
    assert_eq!(order(&db, warm.id), [t[0], t[1], t[2], t[3]]);

    db.move_tracks_in_playlist(warm.id, &[t[3]], PlaylistMove::ToTop)
        .unwrap();
    assert_eq!(newest(&db).summary, "Changed the order of Warm up");
    assert_eq!(order(&db, warm.id), [t[3], t[0], t[1], t[2]]);
    undo_newest(&mut db);
    assert_eq!(order(&db, warm.id), [t[0], t[1], t[2], t[3]]);

    db.undo_playlist_edit(added.id).unwrap();
    assert!(order(&db, warm.id).is_empty());
}

#[test]
fn an_edit_that_changes_nothing_is_not_journaled() {
    let (mut db, t) = library();
    let warm = db.create_playlist("Warm up", None).unwrap();
    db.add_tracks_to_playlist(warm.id, &[t[0]]).unwrap();
    let before = db.recent_operations(10).unwrap().len();
    db.add_tracks_to_playlist(warm.id, &[t[0]]).unwrap();
    db.rename_playlist(warm.id, "Warm up").unwrap();
    db.move_tracks_in_playlist(warm.id, &[t[0]], PlaylistMove::Up)
        .unwrap();
    assert_eq!(db.recent_operations(10).unwrap().len(), before);
}

#[test]
fn renaming_moving_and_making_playlists_and_folders_undo() {
    let (mut db, _) = library();
    let gigs = db.create_playlist_folder("Gigs", None).unwrap();
    assert_eq!(newest(&db).summary, "Made the folder Gigs");
    let warm = db.create_playlist("Warm up", None).unwrap();
    assert_eq!(newest(&db).summary, "Made the playlist Warm up");
    let other = db.create_playlist("Peak", Some(gigs.id)).unwrap();

    db.rename_playlist(warm.id, "Peak").unwrap();
    assert_eq!(newest(&db).summary, "Renamed Warm up to Peak");
    // Moving it into the folder numbers it, and moves the items after it up.
    db.move_playlist(warm.id, NodePlace::Before(other.id))
        .unwrap();
    assert_eq!(newest(&db).summary, "Moved Peak 2");
    assert_eq!(
        sidebar(&db),
        [
            ("Gigs".to_owned(), 0),
            ("Peak 2".to_owned(), 1),
            ("Peak".to_owned(), 1)
        ]
    );
    undo_newest(&mut db);
    assert_eq!(
        sidebar(&db),
        [
            ("Gigs".to_owned(), 0),
            ("Peak".to_owned(), 1),
            ("Peak".to_owned(), 0)
        ]
    );
    undo_newest(&mut db);
    assert_eq!(db.playlist(warm.id).unwrap().unwrap().name, "Warm up");

    // Undo the folder's contents first, then the folder itself.
    db.undo_playlist_edit(db.recent_operations(10).unwrap()[2].id)
        .unwrap();
    assert!(db.playlist(other.id).unwrap().is_none());
    db.undo_playlist_edit(db.recent_operations(10).unwrap()[4].id)
        .unwrap();
    assert_eq!(sidebar(&db), [("Warm up".to_owned(), 0)]);
}

#[test]
fn deleting_a_playlist_or_folder_undoes_with_tracks_names_and_places() {
    let (mut db, t) = library();
    db.create_playlist("Opener", None).unwrap();
    let gigs = db.create_playlist_folder("Gigs", None).unwrap();
    let held = db.create_playlist("Opener", Some(gigs.id)).unwrap();
    db.add_tracks_to_playlist(held.id, &[t[2], t[0]]).unwrap();
    db.create_playlist("Last", None).unwrap();
    let shown = sidebar(&db);

    db.delete_playlist(gigs.id).unwrap();
    assert_eq!(newest(&db).summary, "Deleted the folder Gigs");
    assert_eq!(db.playlist(held.id).unwrap().unwrap().name, "Opener 2");
    undo_newest(&mut db);
    assert_eq!(sidebar(&db), shown);
    assert_eq!(
        db.playlist(held.id).unwrap().unwrap().parent_id,
        Some(gigs.id)
    );

    db.delete_playlist(held.id).unwrap();
    assert_eq!(newest(&db).summary, "Deleted the playlist Opener");
    assert!(db.playlist(held.id).unwrap().is_none());
    undo_newest(&mut db);
    assert_eq!(sidebar(&db), shown);
    assert_eq!(order(&db, held.id), [t[2], t[0]]);
}

#[test]
fn a_copy_and_a_smart_playlist_go_again_on_undo() {
    let (mut db, t) = library();
    let warm = db.create_playlist("Warm up", None).unwrap();
    db.add_tracks_to_playlist(warm.id, &[t[0], t[1]]).unwrap();
    let copy = db.duplicate_playlist(warm.id).unwrap().unwrap();
    assert_eq!(newest(&db).summary, "Made Warm up 2");
    undo_newest(&mut db);
    assert!(db.playlist(copy.id).unwrap().is_none());

    let smart = db
        .create_smart_playlist(
            "Deep",
            &SmartFilters {
                search: Some("Alpha".to_owned()),
                ..SmartFilters::default()
            },
        )
        .unwrap();
    assert_eq!(newest(&db).summary, "Made the smart playlist Deep");
    db.delete_playlist(smart.id).unwrap();
    undo_newest(&mut db);
    let back = db.playlist(smart.id).unwrap().unwrap();
    assert_eq!(back.contents, smart.contents);
}

fn refusal(result: Result<StoredOperation, DbError>) -> PlaylistUndoRefusal {
    match result {
        Err(DbError::PlaylistUndo(refusal)) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_undo_that_no_longer_applies_says_why_and_changes_nothing() {
    let (mut db, t) = library();
    let warm = db.create_playlist("Warm up", None).unwrap();
    db.add_tracks_to_playlist(warm.id, &[t[0]]).unwrap();
    let added = newest(&db).id;

    db.add_tracks_to_playlist(warm.id, &[t[1]]).unwrap();
    db.remove_tracks_from_playlist(warm.id, &[t[0]]).unwrap();
    assert_eq!(
        refusal(db.undo_playlist_edit(added)).to_string(),
        "Warm up has changed since. Undo the later changes first."
    );
    assert_eq!(order(&db, warm.id), [t[1]]);

    let renamed_from = db.create_playlist("Opening", None).unwrap();
    db.rename_playlist(renamed_from.id, "Peak").unwrap();
    let renamed = newest(&db).id;
    db.create_playlist("Opening", None).unwrap();
    assert_eq!(
        refusal(db.undo_playlist_edit(renamed)),
        PlaylistUndoRefusal::NameTaken {
            name: "Opening".to_owned()
        }
    );
    assert_eq!(db.playlist(renamed_from.id).unwrap().unwrap().name, "Peak");

    db.delete_playlist(warm.id).unwrap();
    let second_add = db.recent_operations(10).unwrap()[5].id;
    assert_eq!(
        refusal(db.undo_playlist_edit(second_add)),
        PlaylistUndoRefusal::Gone {
            name: "Warm up".to_owned()
        }
    );

    let gigs = db.create_playlist_folder("Gigs", None).unwrap();
    let made = newest(&db).id;
    db.create_playlist("Inside", Some(gigs.id)).unwrap();
    assert!(matches!(
        refusal(db.undo_playlist_edit(made)),
        PlaylistUndoRefusal::Changed { .. }
    ));
    assert!(db.playlist(gigs.id).unwrap().is_some());
}
