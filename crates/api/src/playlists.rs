use std::sync::{MutexGuard, PoisonError};

use resonance_core::playlists::{NodePlace, PlaylistMove};
use resonance_core::search::FilterPill;
use resonance_db::{Database, DbError, PlaylistContents, PlaylistSummary, SmartFilters};

use crate::command::{
    LibraryPlaylist, PlaylistPlace, PlaylistTreePlace, TrackFilterPill, TrackQuery, UndoReport,
};
use crate::error::ApiError;
use crate::filters::api_term;
use crate::tag_writes::journal_operation;
use crate::{Api, core_track_query};

pub(crate) fn library_playlist(summary: PlaylistSummary) -> LibraryPlaylist {
    LibraryPlaylist {
        track_count: summary.track_count(),
        mirror: summary.is_mirror(),
        folder: summary.is_folder(),
        open: matches!(summary.contents, PlaylistContents::Folder { open: true }),
        id: summary.id,
        name: summary.name,
        position: summary.position,
        parent_id: summary.parent_id,
        depth: summary.depth,
        filters: match summary.contents {
            PlaylistContents::Smart(filters) => Some(smart_query(filters)),
            PlaylistContents::Tracks { .. }
            | PlaylistContents::Mirror { .. }
            | PlaylistContents::Folder { .. } => None,
        },
    }
}

fn smart_query(filters: SmartFilters) -> TrackQuery {
    TrackQuery {
        text: filters.search,
        pill: match filters.pill {
            FilterPill::All => None,
            FilterPill::Favourites => Some(TrackFilterPill::Favourites),
            FilterPill::Recent => Some(TrackFilterPill::Recent),
            FilterPill::Analysed => Some(TrackFilterPill::Analysed),
            FilterPill::Unanalysed => Some(TrackFilterPill::Unanalysed),
        },
        filters: (!filters.terms.is_empty()).then(|| filters.terms.iter().map(api_term).collect()),
        ..TrackQuery::default()
    }
}

fn playlist_error(error: DbError) -> ApiError {
    match error {
        DbError::InvalidPlaylistName(_)
        | DbError::DuplicatePlaylistName { .. }
        | DbError::MirrorPlaylist
        | DbError::SmartPlaylist
        | DbError::PlaylistFolder
        | DbError::PlaylistMove(_)
        | DbError::PlaylistUndo(_) => ApiError::invalid_input(error),
        other => ApiError::library_unreadable(other),
    }
}

pub(crate) fn no_playlist(playlist_id: i64) -> ApiError {
    ApiError::invalid_input(format!("No playlist exists with id {playlist_id}."))
}

/// What changing `playlist_id` left, or why it could not be changed.
fn changed(
    playlist_id: i64,
    result: Result<Option<PlaylistSummary>, DbError>,
) -> Result<LibraryPlaylist, ApiError> {
    result
        .map_err(playlist_error)?
        .map(library_playlist)
        .ok_or_else(|| no_playlist(playlist_id))
}

impl Api {
    fn playlist_library(&self) -> MutexGuard<'_, Database> {
        self.core
            .library
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn playlists(&self) -> Result<Vec<LibraryPlaylist>, ApiError> {
        listed(&self.playlist_library())
    }

    pub(crate) fn create_playlist(
        &self,
        name: &str,
        parent_id: Option<i64>,
    ) -> Result<LibraryPlaylist, ApiError> {
        self.playlist_library()
            .create_playlist(name, parent_id)
            .map(library_playlist)
            .map_err(playlist_error)
    }

    pub(crate) fn create_playlist_folder(
        &self,
        name: &str,
        parent_id: Option<i64>,
    ) -> Result<LibraryPlaylist, ApiError> {
        self.playlist_library()
            .create_playlist_folder(name, parent_id)
            .map(library_playlist)
            .map_err(playlist_error)
    }

    pub(crate) fn move_playlist(
        &self,
        playlist_id: i64,
        to: PlaylistTreePlace,
    ) -> Result<Vec<LibraryPlaylist>, ApiError> {
        let to = match to {
            PlaylistTreePlace::Up => NodePlace::Up,
            PlaylistTreePlace::Down => NodePlace::Down,
            PlaylistTreePlace::Before(id) => NodePlace::Before(id),
            PlaylistTreePlace::After(id) => NodePlace::After(id),
            PlaylistTreePlace::Into(folder) => NodePlace::Into(folder),
        };
        let mut library = self.playlist_library();
        library
            .move_playlist(playlist_id, to)
            .map_err(playlist_error)?;
        listed(&library)
    }

    pub(crate) fn set_playlist_folder_open(
        &self,
        playlist_id: i64,
        open: bool,
    ) -> Result<(), ApiError> {
        let found = self
            .playlist_library()
            .set_playlist_folder_open(playlist_id, open)
            .map_err(playlist_error)?;
        if found {
            Ok(())
        } else {
            Err(no_playlist(playlist_id))
        }
    }

    pub(crate) fn save_smart_playlist(
        &self,
        name: &str,
        query: TrackQuery,
    ) -> Result<LibraryPlaylist, ApiError> {
        let query = core_track_query(Some(query))?;
        let filters = SmartFilters {
            search: query.text,
            pill: query.pill,
            terms: query.filters,
        };
        self.playlist_library()
            .create_smart_playlist(name, &filters)
            .map(library_playlist)
            .map_err(playlist_error)
    }

    pub(crate) fn duplicate_playlist(&self, playlist_id: i64) -> Result<LibraryPlaylist, ApiError> {
        changed(
            playlist_id,
            self.playlist_library().duplicate_playlist(playlist_id),
        )
    }

    pub(crate) fn rename_playlist(
        &self,
        playlist_id: i64,
        name: &str,
    ) -> Result<LibraryPlaylist, ApiError> {
        changed(
            playlist_id,
            self.playlist_library().rename_playlist(playlist_id, name),
        )
    }

    pub(crate) fn delete_playlist(
        &self,
        playlist_id: i64,
    ) -> Result<Vec<LibraryPlaylist>, ApiError> {
        let mut library = self.playlist_library();
        library
            .delete_playlist(playlist_id)
            .map_err(ApiError::library_unreadable)?;
        listed(&library)
    }

    pub(crate) fn add_tracks_to_playlist(
        &self,
        playlist_id: i64,
        track_ids: &[i64],
    ) -> Result<LibraryPlaylist, ApiError> {
        changed(
            playlist_id,
            self.playlist_library()
                .add_tracks_to_playlist(playlist_id, track_ids),
        )
    }

    pub(crate) fn remove_tracks_from_playlist(
        &self,
        playlist_id: i64,
        track_ids: &[i64],
    ) -> Result<LibraryPlaylist, ApiError> {
        changed(
            playlist_id,
            self.playlist_library()
                .remove_tracks_from_playlist(playlist_id, track_ids),
        )
    }

    pub(crate) fn undo_playlist_edit(&self, operation_id: i64) -> Result<UndoReport, ApiError> {
        let operation = self
            .playlist_library()
            .undo_playlist_edit(operation_id)
            .map_err(playlist_error)?;
        Ok(UndoReport {
            operation: journal_operation(operation),
            restored: 0,
        })
    }

    pub(crate) fn move_tracks_in_playlist(
        &self,
        playlist_id: i64,
        track_ids: &[i64],
        to: PlaylistPlace,
    ) -> Result<(), ApiError> {
        let to = match to {
            PlaylistPlace::Up => PlaylistMove::Up,
            PlaylistPlace::Down => PlaylistMove::Down,
            PlaylistPlace::Top => PlaylistMove::ToTop,
            PlaylistPlace::Bottom => PlaylistMove::ToBottom,
            PlaylistPlace::Before(track_id) => PlaylistMove::Before(track_id),
        };
        let found = self
            .playlist_library()
            .move_tracks_in_playlist(playlist_id, track_ids, to)
            .map_err(playlist_error)?;
        if found {
            Ok(())
        } else {
            Err(no_playlist(playlist_id))
        }
    }
}

fn listed(library: &Database) -> Result<Vec<LibraryPlaylist>, ApiError> {
    library
        .playlists()
        .map(|items| items.into_iter().map(library_playlist).collect())
        .map_err(ApiError::library_unreadable)
}
