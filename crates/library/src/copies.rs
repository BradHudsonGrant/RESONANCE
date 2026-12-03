//! A track's other copies and versions, and keeping one copy of a recording.

use std::fmt;
use std::fs;
use std::path::PathBuf;

use resonance_core::duplicates::{
    CopyFacts, Encoding, PairKind, classify_asset_pair, compare_copies, plan_folds,
};
use resonance_core::journal::OperationKind;
use resonance_db::{Database, DbError, StoredCopy, StoredOperation};

use crate::identity::full_asset_path;
use crate::journal::{self, JournalError, Step};

#[derive(Debug)]
pub enum CopiesError {
    TrackNotFound {
        track_id: i64,
    },
    /// The file asked to be kept is not a copy of the track's recording.
    NotACopy {
        asset_id: i64,
    },
    /// The file asked to be kept is missing, so it cannot replace the others.
    KeptFileMissing {
        asset_id: i64,
    },
    /// Keeping the copy stopped, and what it had done was put back.
    Journal(JournalError),
    Database(DbError),
}

impl fmt::Display for CopiesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackNotFound { track_id } => {
                write!(f, "Track #{track_id} is no longer in the library.")
            }
            Self::NotACopy { asset_id } => {
                write!(f, "File #{asset_id} is not a copy of this recording.")
            }
            Self::KeptFileMissing { asset_id } => {
                write!(f, "File #{asset_id} is missing, so it cannot be kept.")
            }
            Self::Journal(source) => source.fmt(f),
            Self::Database(source) => source.fmt(f),
        }
    }
}

impl std::error::Error for CopiesError {}

impl From<DbError> for CopiesError {
    fn from(source: DbError) -> Self {
        Self::Database(source)
    }
}

impl From<JournalError> for CopiesError {
    fn from(source: JournalError) -> Self {
        match source {
            JournalError::Database(source) => Self::Database(source),
            other => Self::Journal(other),
        }
    }
}

/// One file next to the track's own, and how it relates to it.
#[derive(Debug, Clone, PartialEq)]
pub struct RelatedFile {
    pub file: StoredCopy,
    pub kind: PairKind,
}

/// A track's own files, its copies on other tracks and its versions.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackCopies {
    pub track_id: i64,
    /// The track's own files, the one it plays first. Later ones are related to the first.
    pub files: Vec<RelatedFile>,
    /// Files on other tracks with the same recording, best first.
    pub copies: Vec<RelatedFile>,
    /// One file per other track that holds a different version of the song.
    pub versions: Vec<RelatedFile>,
    /// The copy worth keeping when there is more than one, by encoding.
    pub keep_asset_id: Option<i64>,
}

impl TrackCopies {
    /// Every copy of the recording: the track's own files and the copies on other tracks.
    pub fn group(&self) -> impl Iterator<Item = &RelatedFile> {
        self.files.iter().chain(&self.copies)
    }
}

fn encoding(file: &StoredCopy) -> Encoding {
    Encoding::of(
        file.format,
        file.bitrate_kbps,
        file.sample_rate,
        file.bit_depth,
        file.flagged,
    )
}

fn facts(file: &StoredCopy) -> CopyFacts<'_> {
    CopyFacts {
        byte_hash: file.byte_hash,
        audio_hash: file.audio_hash,
        fingerprint: file.fingerprint.as_deref(),
        duration_ms: file.duration_ms,
        artist: file.artist.as_deref(),
        title: Some(file.title.as_str()),
        encoding: encoding(file),
    }
}

/// Files that are present come first, then the better encoding, then the older file.
fn keep_order(left: &StoredCopy, right: &StoredCopy) -> std::cmp::Ordering {
    left.missing
        .cmp(&right.missing)
        .then_with(|| compare_copies(&encoding(left), &encoding(right)))
        .then_with(|| left.asset_id.cmp(&right.asset_id))
}

/// Sorts every file that could relate to `track_id`'s first file into copies and versions.
pub fn find_copies(database: &Database, track_id: i64) -> Result<TrackCopies, CopiesError> {
    let own = database.track_files(track_id)?;
    let Some(first) = own.first().cloned() else {
        return Err(CopiesError::TrackNotFound { track_id });
    };
    let first_facts = facts(&first);
    let files: Vec<RelatedFile> = own
        .into_iter()
        .enumerate()
        .map(|(index, file)| {
            let kind = if index == 0 {
                PairKind::ByteIdentical
            } else {
                classify_asset_pair(&first_facts, &facts(&file))
            };
            RelatedFile { file, kind }
        })
        .collect();

    let mut copies = Vec::new();
    let mut versions: Vec<RelatedFile> = Vec::new();
    for file in database.copy_candidates(&first)? {
        let kind = classify_asset_pair(&first_facts, &facts(&file));
        if kind.is_copy() {
            copies.push(RelatedFile { file, kind });
        } else if kind.is_version() {
            let primary = file.is_primary;
            match versions
                .iter_mut()
                .find(|seen| seen.file.track_id == file.track_id)
            {
                Some(seen) if primary && !seen.file.is_primary => {
                    *seen = RelatedFile { file, kind };
                }
                Some(_) => {}
                None => versions.push(RelatedFile { file, kind }),
            }
        }
    }
    copies.sort_by(|left, right| keep_order(&left.file, &right.file));

    let group_size = files.iter().filter(|file| file.kind.is_copy()).count() + copies.len();
    let keep_asset_id = (group_size > 1)
        .then(|| {
            files
                .iter()
                .filter(|file| file.kind.is_copy())
                .chain(&copies)
                .min_by(|left, right| keep_order(&left.file, &right.file))
                .map(|best| best.file.asset_id)
        })
        .flatten();

    Ok(TrackCopies {
        track_id,
        files,
        copies,
        versions,
        keep_asset_id,
    })
}

/// What keeping one copy did.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptCopy {
    pub track_id: i64,
    pub asset_id: i64,
    /// Files moved to the bin, or already gone from disk, and taken out of the library.
    pub removed: Vec<PathBuf>,
    /// The journaled operation History shows and undo reverses. `None` when there was no other
    /// copy to take out.
    pub operation: Option<StoredOperation>,
}

fn file_count(count: usize) -> String {
    match count {
        1 => "1 file".to_owned(),
        count => format!("{count} files"),
    }
}

/// Keeps `keep_asset_id` as the one file of `track_id`'s recording, as one journaled operation.
/// Every other copy leaves the library and goes to the bin, and its track is folded into the
/// kept file's track, so its collections, favourite and edited tags stay. The other tracks and
/// their rows are only hidden, so undo fetches each file back from the bin and splits the tracks
/// again with everything they held. Versions are never touched. When a file cannot go to the
/// bin, everything done so far is put back.
pub fn keep_copy(
    database: &mut Database,
    track_id: i64,
    keep_asset_id: i64,
) -> Result<KeptCopy, CopiesError> {
    let found = find_copies(database, track_id)?;
    let Some(kept) = found
        .group()
        .find(|related| related.kind.is_copy() && related.file.asset_id == keep_asset_id)
        .map(|related| related.file.clone())
    else {
        return Err(CopiesError::NotACopy {
            asset_id: keep_asset_id,
        });
    };
    if kept.missing {
        return Err(CopiesError::KeptFileMissing {
            asset_id: keep_asset_id,
        });
    }
    let others: Vec<StoredCopy> = found
        .group()
        .filter(|related| related.kind.is_copy() && related.file.asset_id != keep_asset_id)
        .map(|related| related.file.clone())
        .collect();

    let mut folded: Vec<i64> = Vec::new();
    for other in &others {
        if other.track_id != kept.track_id && !folded.contains(&other.track_id) {
            folded.push(other.track_id);
        }
    }
    let marks = folded
        .iter()
        .map(|track| database.track_marks(*track))
        .collect::<Result<Vec<_>, _>>()?;
    let folds = plan_folds(&database.track_marks(kept.track_id)?, &marks);

    let mut steps: Vec<Step> = folded
        .iter()
        .zip(folds)
        .map(|(track, fold)| Step::FoldTrack {
            kept: kept.track_id,
            folded: *track,
            fold,
        })
        .collect();
    let mut removed = Vec::with_capacity(others.len());
    let mut moved = 0;
    for other in &others {
        steps.push(Step::HideAsset {
            asset_id: other.asset_id,
        });
        let path = full_asset_path(&other.source_folder, &other.path);
        if let Ok(metadata) = fs::metadata(&path) {
            steps.push(Step::TrashFile {
                path: path.clone(),
                size_bytes: metadata.len(),
            });
            moved += 1;
        }
        removed.push(path);
    }
    if let Some(before) = database.primary_asset(kept.track_id)?
        && before != kept.asset_id
    {
        steps.push(Step::MakePrimary {
            asset_id: kept.asset_id,
            before,
        });
    }
    if others.is_empty() {
        return Ok(KeptCopy {
            track_id: kept.track_id,
            asset_id: kept.asset_id,
            removed,
            operation: None,
        });
    }

    let gone = others.len() - moved;
    let mut summary = format!(
        "Kept 1 copy of {} and moved {} to the bin",
        kept.title,
        file_count(moved)
    );
    if gone > 0 {
        summary.push_str(&format!(", {} already gone", file_count(gone)));
    }
    let forward = serde_json::json!({
        "track": kept.track_id,
        "kept": kept.asset_id,
        "removed": others.iter().map(|other| other.asset_id).collect::<Vec<_>>(),
    })
    .to_string();
    let operation = journal::apply(
        database,
        OperationKind::KeepCopy,
        &summary,
        &forward,
        &steps,
    )?;
    Ok(KeptCopy {
        track_id: kept.track_id,
        asset_id: kept.asset_id,
        removed,
        operation: Some(operation),
    })
}
