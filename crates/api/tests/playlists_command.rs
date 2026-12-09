#![allow(
    clippy::unwrap_used,
    reason = "every function in this file is test code"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use resonance_api::Api;
use resonance_api::command::{
    LibraryPlaylist, PlaylistTreePlace, Request, Response, TrackPage, TrackPlaylist, TrackQuery,
};
use resonance_api::error::ErrorCode;
use resonance_db::Database;
use resonance_fixtures::signal::Signal;

fn folder(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let unique = format!(
        "{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("api-playlists")
        .join(name)
        .join(unique);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn tone(path: &Path, freq: f64) {
    Signal::tone(freq, 0.1, -6.0, 48_000)
        .write_wav(path)
        .unwrap();
}

fn query_tracks(api: &Api, playlist_id: Option<i64>) -> TrackPage {
    match api
        .handle(Request::Tracks {
            offset: 0,
            limit: 50,
            query: Some(TrackQuery {
                playlist_id,
                ..TrackQuery::default()
            }),
        })
        .unwrap()
    {
        Response::Tracks(page) => page,
        other => panic!("expected tracks, got {other:?}"),
    }
}

fn create(api: &Api, name: &str) -> LibraryPlaylist {
    match api
        .handle(Request::CreatePlaylist {
            name: name.to_owned(),
            parent_id: None,
        })
        .unwrap()
    {
        Response::CreatePlaylist(col) => col,
        other => panic!("expected CreatePlaylist, got {other:?}"),
    }
}

#[test]
fn api_playlist_crud_filtering_and_validation() {
    let music = folder("crud");
    tone(&music.join("Opener.wav"), 440.0);
    tone(&music.join("Closer.wav"), 550.0);
    let api = Api::new(Database::open_in_memory().unwrap());

    api.handle(Request::Scan {
        folder: music.to_str().unwrap().to_owned(),
    })
    .unwrap();

    let all = query_tracks(&api, None);
    assert_eq!(all.total, 2);

    let blank_err = api
        .handle(Request::CreatePlaylist {
            name: "  ".to_owned(),
            parent_id: None,
        })
        .unwrap_err();
    assert_eq!(blank_err.code, ErrorCode::BadRequest);

    let warm = create(&api, "Warm Up");
    let dup_err = api
        .handle(Request::CreatePlaylist {
            name: "warm up".to_owned(),
            parent_id: None,
        })
        .unwrap_err();
    assert_eq!(dup_err.code, ErrorCode::BadRequest);

    let added = match api
        .handle(Request::AddTracksToPlaylist {
            playlist_id: warm.id,
            track_ids: vec![all.tracks[1].id, all.tracks[0].id],
        })
        .unwrap()
    {
        Response::AddTracksToPlaylist(col) => col,
        other => panic!("expected AddTracksToPlaylist, got {other:?}"),
    };
    assert_eq!(added.track_count, Some(2));

    let renamed = match api
        .handle(Request::RenamePlaylist {
            playlist_id: warm.id,
            name: "Late Night".to_owned(),
        })
        .unwrap()
    {
        Response::RenamePlaylist(col) => col,
        other => panic!("expected RenamePlaylist, got {other:?}"),
    };
    assert_eq!(renamed.name, "Late Night");

    let in_playlist = query_tracks(&api, Some(warm.id));
    assert_eq!(in_playlist.total, 2);
    assert_eq!(in_playlist.tracks[0].title, "Opener");
    assert_eq!(
        in_playlist.tracks[0].playlists,
        vec![TrackPlaylist {
            id: warm.id,
            name: "Late Night".to_owned(),
        }]
    );

    let removed = match api
        .handle(Request::RemoveTracksFromPlaylist {
            playlist_id: warm.id,
            track_ids: vec![all.tracks[1].id],
        })
        .unwrap()
    {
        Response::RemoveTracksFromPlaylist(col) => col,
        other => panic!("expected RemoveTracksFromPlaylist, got {other:?}"),
    };
    assert_eq!(removed.track_count, Some(1));

    let after_delete = match api
        .handle(Request::DeletePlaylist {
            playlist_id: warm.id,
        })
        .unwrap()
    {
        Response::DeletePlaylist(list) => list,
        other => panic!("expected DeletePlaylist, got {other:?}"),
    };
    assert!(after_delete.is_empty());
    assert_eq!(query_tracks(&api, None).total, 2);
    assert!(music.join("Opener.wav").exists());
}

#[test]
fn external_file_rename_through_api_scan_and_identify_preserves_playlist() {
    let music = folder("external-rename");
    let before = music.join("Before Name.wav");
    let after = music.join("After Name.wav");
    tone(&before, 330.0);

    let api = Api::new(Database::open_in_memory().unwrap());
    api.handle(Request::Scan {
        folder: music.to_str().unwrap().to_owned(),
    })
    .unwrap();
    api.handle(Request::Identify).unwrap();

    let track = query_tracks(&api, None).tracks.pop().unwrap();
    let col = create(&api, "Renamed Test");
    api.handle(Request::AddTracksToPlaylist {
        playlist_id: col.id,
        track_ids: vec![track.id],
    })
    .unwrap();

    fs::rename(&before, &after).unwrap();
    api.handle(Request::Scan {
        folder: music.to_str().unwrap().to_owned(),
    })
    .unwrap();
    api.handle(Request::Identify).unwrap();

    let playlists = match api.handle(Request::Playlists).unwrap() {
        Response::Playlists(list) => list,
        other => panic!("expected Playlists, got {other:?}"),
    };
    assert_eq!(playlists[0].track_count, Some(1));

    let in_playlist = query_tracks(&api, Some(col.id));
    assert_eq!(in_playlist.total, 1);
    assert_eq!(in_playlist.tracks[0].id, track.id);
    assert_eq!(in_playlist.tracks[0].title, "After Name");
    assert_eq!(
        in_playlist.tracks[0].playlists,
        vec![TrackPlaylist {
            id: col.id,
            name: "Renamed Test".to_owned(),
        }]
    );
}

#[test]
fn tracks_move_to_a_place_named_in_the_request() {
    let music = folder("move");
    tone(&music.join("one.wav"), 220.0);
    tone(&music.join("two.wav"), 440.0);
    let api = Api::new_silent(Database::open_in_memory().unwrap());
    api.handle(Request::Scan {
        folder: music.to_str().unwrap().to_owned(),
    })
    .unwrap();
    let playlist = create(&api, "Warm up").id;
    let ids: Vec<i64> = query_tracks(&api, None)
        .tracks
        .iter()
        .map(|track| track.id)
        .collect();
    api.handle(Request::AddTracksToPlaylist {
        playlist_id: playlist,
        track_ids: ids.clone(),
    })
    .unwrap();

    let last = *ids.last().unwrap();
    let request = serde_json::from_value(serde_json::json!({
        "command": "move_tracks_in_playlist",
        "params": { "playlist_id": playlist, "track_ids": [last], "to": { "before": ids[0] } }
    }))
    .unwrap();
    api.handle(request).unwrap();

    let first = query_tracks(&api, Some(playlist)).tracks.remove(0);
    assert_eq!((first.id, first.playlist_position), (last, Some(1)));
}

#[test]
fn folders_hold_playlists_and_move_through_the_api() {
    let api = Api::new(Database::open_in_memory().unwrap());
    let folder = match api
        .handle(Request::CreatePlaylistFolder {
            name: "Gigs".to_owned(),
            parent_id: None,
        })
        .unwrap()
    {
        Response::CreatePlaylistFolder(folder) => folder,
        other => panic!("expected CreatePlaylistFolder, got {other:?}"),
    };
    assert!(folder.folder);
    assert!(!folder.open);
    assert_eq!(folder.track_count, None);
    let peak = create(&api, "Peak");

    let listed = match api
        .handle(Request::MovePlaylist {
            playlist_id: peak.id,
            to: PlaylistTreePlace::Into(Some(folder.id)),
        })
        .unwrap()
    {
        Response::MovePlaylist(listed) => listed,
        other => panic!("expected MovePlaylist, got {other:?}"),
    };
    let shape: Vec<(&str, Option<i64>, u32)> = listed
        .iter()
        .map(|playlist| (playlist.name.as_str(), playlist.parent_id, playlist.depth))
        .collect();
    assert_eq!(shape, [("Gigs", None, 0), ("Peak", Some(folder.id), 1)]);

    api.handle(Request::SetPlaylistFolderOpen {
        playlist_id: folder.id,
        open: true,
    })
    .unwrap();
    let refused = api
        .handle(Request::MovePlaylist {
            playlist_id: folder.id,
            to: PlaylistTreePlace::Into(Some(peak.id)),
        })
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::BadRequest);
    match api.handle(Request::Playlists).unwrap() {
        Response::Playlists(list) => assert!(list[0].open),
        other => panic!("expected Playlists, got {other:?}"),
    }
}
