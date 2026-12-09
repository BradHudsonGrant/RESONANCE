#![allow(
    clippy::unwrap_used,
    reason = "every function in this file is test code"
)]

use std::fs;
use std::path::PathBuf;

use resonance_api::Api;
use resonance_api::command::{
    JournalOperation, OperationKindName, OperationStateName, Request, Response,
};
use resonance_api::error::ErrorCode;
use resonance_db::Database;
use resonance_fixtures::signal::Signal;
use serde_json::json;

fn request(value: serde_json::Value) -> Request {
    serde_json::from_value(value).unwrap()
}

fn recent(api: &Api) -> Vec<JournalOperation> {
    let Response::RecentOperations(recent) =
        api.handle(Request::RecentOperations { limit: 20 }).unwrap()
    else {
        panic!("expected the journal");
    };
    recent
}

/// Undoes the newest change that can be, as `Ctrl+Z` does.
fn undo_newest(api: &Api) -> JournalOperation {
    let newest = recent(api)
        .into_iter()
        .find(|operation| operation.can_undo)
        .unwrap();
    let Response::UndoOperation(report) = api
        .handle(Request::UndoOperation {
            operation_id: newest.id,
        })
        .unwrap()
    else {
        panic!("expected an undo report");
    };
    report.operation
}

fn playlist_tracks(api: &Api, playlist_id: i64) -> u32 {
    let Response::Playlists(playlists) = api.handle(Request::Playlists).unwrap() else {
        panic!("expected playlists");
    };
    playlists
        .into_iter()
        .find(|playlist| playlist.id == playlist_id)
        .and_then(|playlist| playlist.track_count)
        .unwrap()
}

#[test]
fn playlist_edits_and_file_changes_undo_newest_first_in_one_order() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("playlist_undo_command");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("tone.wav");
    Signal::tone(440.0, 1.0, -6.0, 44_100)
        .write_wav(&path)
        .unwrap();
    let api = Api::new_silent(Database::open_in_memory().unwrap());
    api.handle(Request::Scan {
        folder: folder.display().to_string(),
    })
    .unwrap();
    let Response::Tracks(page) = api
        .handle(Request::Tracks {
            offset: 0,
            limit: 1,
            query: None,
        })
        .unwrap()
    else {
        panic!("expected tracks");
    };
    let track_id = page.tracks[0].id;

    let Response::CreatePlaylist(warm) = api
        .handle(request(json!({
            "command": "create_playlist",
            "params": { "name": "Warm up", "parent_id": null }
        })))
        .unwrap()
    else {
        panic!("expected a playlist");
    };
    api.handle(Request::AddTracksToPlaylist {
        playlist_id: warm.id,
        track_ids: vec![track_id],
    })
    .unwrap();
    let bytes = fs::read(&path).unwrap();
    api.handle(request(json!({
        "command": "set_user_tag",
        "params": { "track_ids": [track_id], "edits": [{ "field": "title", "value": "Sunrise" }] }
    })))
    .unwrap();
    api.handle(request(
        json!({ "command": "apply_tag_writes", "params": { "track_ids": [track_id] } }),
    ))
    .unwrap();
    api.handle(Request::RemoveTracksFromPlaylist {
        playlist_id: warm.id,
        track_ids: vec![track_id],
    })
    .unwrap();

    let journal = recent(&api);
    let words: Vec<(&str, OperationKindName)> = journal
        .iter()
        .map(|operation| (operation.summary.as_str(), operation.kind))
        .collect();
    assert_eq!(
        words,
        [
            (
                "Removed 1 track from Warm up",
                OperationKindName::EditPlaylists
            ),
            ("Wrote tags to 1 file", OperationKindName::WriteTags),
            ("Added 1 track to Warm up", OperationKindName::EditPlaylists),
            (
                "Made the playlist Warm up",
                OperationKindName::EditPlaylists
            ),
        ]
    );
    assert!(journal.iter().all(|operation| operation.can_undo));

    assert_eq!(undo_newest(&api).state, OperationStateName::Undone);
    assert_eq!(playlist_tracks(&api, warm.id), 1);
    assert_ne!(fs::read(&path).unwrap(), bytes);
    undo_newest(&api);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(playlist_tracks(&api, warm.id), 1);
    undo_newest(&api);
    assert_eq!(playlist_tracks(&api, warm.id), 0);

    api.handle(Request::DeletePlaylist {
        playlist_id: warm.id,
    })
    .unwrap();
    let made = recent(&api)
        .into_iter()
        .find(|operation| operation.summary == "Made the playlist Warm up")
        .unwrap();
    let error = api
        .handle(Request::UndoOperation {
            operation_id: made.id,
        })
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(
        error.message,
        "Warm up has been deleted since, so this can't be undone."
    );
    assert_eq!(undo_newest(&api).summary, "Deleted the playlist Warm up");
    assert_eq!(playlist_tracks(&api, warm.id), 0);
}
