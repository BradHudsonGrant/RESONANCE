//! Batch tag operations, release-wide edits and multi-track proposal decisions for Prep.

use resonance_core::library::TagField;
use resonance_core::prep::{
    TextCase, clear_edits, find_and_replace_edits, fix_case_edits, parent_folder,
    release_edits_from, set_edits,
};
use resonance_core::staging::{effective_tags, fields_to_accept_above, staging_diff};
use rusqlite::{OptionalExtension, params};

use crate::artwork::{accept_proposed_artwork_in_tx, skip_proposed_artwork_in_tx};
use crate::search::now_unix_ns;
use crate::tags::{AcceptReport, accept_in_tx, tag_layers_of};
use crate::{Database, DbError};

/// A track and the new value of each field an edit changes on it.
pub type TrackEdits = (i64, Vec<(TagField, String)>);

/// A batch tag tool run across a selection, release or Prep batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchTagOperation {
    /// Sets one or more fields. A blank value changes nothing.
    SetFields { edits: Vec<(TagField, String)> },
    /// Blanks `fields`, hiding the file's values.
    ClearFields { fields: Vec<TagField> },
    /// Replaces text across `fields` (or all text fields when empty).
    FindAndReplace {
        fields: Vec<TagField>,
        find: String,
        replace: String,
        case_sensitive: bool,
    },
    /// Fixes casing across `fields` (or the default text fields when empty), preserving DJ
    /// acronyms (`UK`, `DJ`, `EP`, `VIP`, `LP`, `MC`, `II`).
    FixCase {
        fields: Vec<TagField>,
        case: TextCase,
    },
    /// Copies release-level fields (`Album`, `Label`, `CatNo`, `Year`) from `source_track_id` to
    /// the target tracks or every track in the same release folder.
    ApplyReleaseFields {
        source_track_id: i64,
        fields: Vec<TagField>,
    },
}

impl Database {
    /// Track IDs with pending field or artwork proposals, in track order.
    pub fn pending_prep_track_ids(&self, limit: u32) -> Result<Vec<i64>, DbError> {
        let mut stmt = self.connection.prepare_cached(
            "SELECT track_id FROM (
                 SELECT track_id FROM proposed_tag WHERE status = 'pending'
                 UNION
                 SELECT track_id FROM proposed_artwork WHERE status = 'pending'
             )
             ORDER BY track_id LIMIT ?1",
        )?;
        let ids = stmt
            .query_map([limit], |row| row.get(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        Ok(ids)
    }

    /// Number of tracks with pending field or artwork proposals.
    pub fn count_pending_prep_tracks(&self) -> Result<u32, DbError> {
        Ok(self
            .connection
            .prepare_cached(
                "SELECT count(*) FROM (
                     SELECT track_id FROM proposed_tag WHERE status = 'pending'
                     UNION
                     SELECT track_id FROM proposed_artwork WHERE status = 'pending'
                 )",
            )?
            .query_row([], |row| row.get(0))?)
    }

    /// Accepts proposals for `track_ids` in one transaction. When `fields` is empty, takes all
    /// pending unlocked changing proposals on each track; when `fields` is given, takes those
    /// fields even if locked by the user.
    pub fn accept_proposals_for_tracks(
        &mut self,
        track_ids: &[i64],
        fields: &[TagField],
    ) -> Result<AcceptReport, DbError> {
        self.accept_prep_proposals(track_ids, fields, false, None)
    }

    /// Atomically accepts `fields` (or all pending unlocked changing proposals when `fields` is
    /// empty), optionally skips remaining untouched pending proposals, and applies or skips
    /// pending artwork in one transaction.
    pub fn accept_prep_proposals(
        &mut self,
        track_ids: &[i64],
        fields: &[TagField],
        skip_remaining: bool,
        include_artwork: Option<bool>,
    ) -> Result<AcceptReport, DbError> {
        let tx = self.connection.transaction()?;
        let now = now_unix_ns();
        let mut report = AcceptReport::default();
        let accept_art = include_artwork.unwrap_or(fields.is_empty() && !skip_remaining);

        for &track_id in track_ids {
            let Some(layers) = tag_layers_of(&tx, track_id)? else {
                continue;
            };
            let target_fields: Vec<TagField> = if fields.is_empty() {
                if skip_remaining {
                    Vec::new()
                } else {
                    let diff = staging_diff(&layers.file, &layers.user, &layers.proposals);
                    fields_to_accept_above(&diff, 0.0)
                }
            } else {
                fields.to_vec()
            };
            let accepted = accept_in_tx(&tx, track_id, &target_fields, now)?;
            if skip_remaining {
                tx.prepare_cached(
                    "UPDATE proposed_tag SET status = 'skipped', updated_ns = ?2
                     WHERE track_id = ?1 AND status = 'pending'",
                )?
                .execute(params![track_id, now])?;
            }
            let art_accepted = if accept_art {
                accept_proposed_artwork_in_tx(&tx, track_id)?
            } else {
                if skip_remaining {
                    let _ = skip_proposed_artwork_in_tx(&tx, track_id)?;
                }
                false
            };
            let delta = accepted + u32::from(art_accepted);
            if delta > 0 {
                report.tracks += 1;
                report.fields += delta;
            }
        }

        tx.commit()?;
        Ok(report)
    }

    /// Skips pending proposals for `fields` (or all pending proposals when `fields` is empty)
    /// across `track_ids` in one transaction.
    pub fn skip_proposals_for_tracks(
        &mut self,
        track_ids: &[i64],
        fields: &[TagField],
    ) -> Result<u32, DbError> {
        let tx = self.connection.transaction()?;
        let now = now_unix_ns();
        let mut skipped = 0usize;

        for &track_id in track_ids {
            if fields.is_empty() {
                skipped += tx.execute(
                    "UPDATE proposed_tag SET status = 'skipped', updated_ns = ?2
                     WHERE track_id = ?1 AND status = 'pending'",
                    params![track_id, now],
                )?;
            } else {
                for field in fields {
                    skipped += tx.execute(
                        "UPDATE proposed_tag SET status = 'skipped', updated_ns = ?3
                         WHERE track_id = ?1 AND field = ?2 AND status = 'pending'",
                        params![track_id, field.name(), now],
                    )?;
                }
            }
        }

        tx.commit()?;
        Ok(u32::try_from(skipped).unwrap_or(u32::MAX))
    }

    /// Every track whose primary included file sits in the same release folder (or shares the
    /// same album in the same source when at the source root) as `track_id`.
    pub fn tracks_in_same_release(&self, track_id: i64) -> Result<Vec<i64>, DbError> {
        let row: Option<(i64, String, Option<String>)> = self
            .connection
            .prepare_cached(
                "SELECT source_id, path, tag_album FROM asset
                 WHERE track_id = ?1 AND is_primary = 1 AND included = 1 LIMIT 1",
            )?
            .query_row([track_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()?;
        let Some((source_id, path, tag_album)) = row else {
            return Ok(Vec::new());
        };

        let folder = parent_folder(&path);
        if !folder.is_empty() {
            let sep = if path.contains('/') { '/' } else { '\\' };
            let prefix = format!("{folder}{sep}");
            let upper_sep = char::from_u32(sep as u32 + 1).unwrap_or(sep);
            let upper = format!("{folder}{upper_sep}");
            let mut stmt = self.connection.prepare_cached(
                "SELECT track_id, path FROM asset
                 WHERE source_id = ?1 AND is_primary = 1 AND included = 1
                   AND path >= ?2 AND path < ?3
                 ORDER BY track_id",
            )?;
            let rows = stmt.query_map(params![source_id, prefix, upper], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut tracks = Vec::new();
            for row in rows {
                let (candidate_track_id, candidate_path) = row?;
                if parent_folder(&candidate_path).eq_ignore_ascii_case(folder) {
                    tracks.push(candidate_track_id);
                }
            }
            return Ok(tracks);
        }

        if let Some(album) = tag_album.filter(|a| !a.is_empty()) {
            let mut stmt = self.connection.prepare_cached(
                "SELECT track_id FROM asset
                 WHERE source_id = ?1 AND is_primary = 1 AND included = 1 AND tag_album = ?2
                 ORDER BY track_id",
            )?;
            let siblings = stmt
                .query_map(params![source_id, album], |row| row.get(0))?
                .collect::<Result<Vec<i64>, _>>()?;
            if !siblings.is_empty() {
                return Ok(siblings);
            }
        }

        Ok(vec![track_id])
    }

    /// What a batch tag operation would change on each of `track_ids`, leaving out tracks it
    /// would not. An empty value clears the field.
    /// For `ApplyReleaseFields`, uses `track_ids` when multiple tracks were passed, or discovers
    /// every track in the same release folder as `source_track_id` when `track_ids` has 0 or 1.
    pub fn batch_tag_edits(
        &self,
        track_ids: &[i64],
        operation: &BatchTagOperation,
    ) -> Result<Vec<TrackEdits>, DbError> {
        let targets: Vec<i64> = match operation {
            BatchTagOperation::ApplyReleaseFields {
                source_track_id, ..
            } if track_ids.len() <= 1 => self.tracks_in_same_release(*source_track_id)?,
            _ => track_ids.to_vec(),
        };
        let release_values: Vec<(TagField, String)> = match operation {
            BatchTagOperation::ApplyReleaseFields {
                source_track_id,
                fields,
            } => {
                let Some(layers) = self.tag_layers(*source_track_id)? else {
                    return Ok(Vec::new());
                };
                let effective = effective_tags(&layers.file, &layers.user);
                release_edits_from(&effective, &layers.proposals, fields)
            }
            _ => Vec::new(),
        };

        let mut changed = Vec::new();
        for track_id in targets {
            let Some(layers) = self.tag_layers(track_id)? else {
                continue;
            };
            let effective = effective_tags(&layers.file, &layers.user);
            let edits = match operation {
                BatchTagOperation::SetFields { edits } => set_edits(&effective, edits),
                BatchTagOperation::ClearFields { fields } => clear_edits(&effective, fields),
                BatchTagOperation::FindAndReplace {
                    fields,
                    find,
                    replace,
                    case_sensitive,
                } => find_and_replace_edits(&effective, fields, find, replace, *case_sensitive),
                BatchTagOperation::FixCase { fields, case } => {
                    fix_case_edits(&effective, fields, *case)
                }
                BatchTagOperation::ApplyReleaseFields { .. } => release_values
                    .iter()
                    .filter(|edit| !effective.contains(edit))
                    .cloned()
                    .collect(),
            };
            if !edits.is_empty() {
                changed.push((track_id, edits));
            }
        }
        Ok(changed)
    }
}
