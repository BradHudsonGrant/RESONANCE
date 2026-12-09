//! Keeps each file's Ready status, worked out by [`resonance_core::ready`].
//!
//! Triggers note the tracks whose facts changed in `ready_stale`. Reads go through
//! [`Database::settled`], which works those tracks out first, so no writer has to remember to.

use std::collections::HashMap;

use resonance_core::analysis::AnalysisProvenance;
use resonance_core::identify::Step;
use resonance_core::library::TagField;
use resonance_core::prep::{NOTICED_TAGS, PrepStage};
use resonance_core::quality::QualityKind;
use resonance_core::ready::ReadyFacts;
use rusqlite::{Connection, params};

use crate::analysis::ANALYSED_SQL;
use crate::{Database, DbError};

/// The order of `missing_tags` in [`facts_sql`].
fn missing_tag_sql(tag: TagField) -> &'static str {
    match tag {
        TagField::Title => "asset.title_tagged = 0",
        TagField::Artist => "asset.sort_artist IS NULL",
        TagField::Genre => "asset.tag_genre IS NULL",
        TagField::Label => "asset.tag_label IS NULL",
        TagField::Year => "asset.tag_year IS NULL",
        // No other tag is noticed, and a test holds `NOTICED_TAGS` to this list.
        _ => "0",
    }
}

/// What Ready is decided from, for every file of the stale tracks.
fn facts_sql() -> String {
    let quoted = |names: Vec<&str>| {
        names
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let spoiling = quoted(
        QualityKind::ALL
            .into_iter()
            .filter(|kind| kind.spoils_the_file())
            .map(QualityKind::name)
            .collect(),
    );
    // A suggestion waits only for a field written to files that the user has not set.
    let library_only = quoted(
        TagField::ALL
            .into_iter()
            .filter(|field| !field.is_written_to_files())
            .map(TagField::name)
            .collect(),
    );
    // A search that ran but had a provider fail is stored as not complete, so the next pass
    // retries it. It has still been searched, and the stage says so.
    let online_steps = Step::ALL
        .into_iter()
        .filter(|step| step.is_online())
        .map(|step| format!("found.steps_json LIKE '%\"step\":\"{}\"%'", step.name()))
        .collect::<Vec<_>>()
        .join(" OR ");
    let missing_tags = NOTICED_TAGS.map(missing_tag_sql).join(", ");
    format!(
        "SELECT asset.id,
             asset.missing_since IS NOT NULL,
             EXISTS (SELECT 1 FROM quality_flag
                     WHERE quality_flag.asset_id = asset.id AND quality_flag.kind IN ({spoiling})),
             EXISTS (SELECT 1 FROM proposed_tag p
                     WHERE p.track_id = asset.track_id AND p.status = 'pending'
                       AND p.field NOT IN ({library_only})
                       AND NOT EXISTS (SELECT 1 FROM user_tag u
                                       WHERE u.track_id = p.track_id AND u.field = p.field))
                 OR EXISTS (SELECT 1 FROM proposed_artwork
                            WHERE proposed_artwork.track_id = asset.track_id
                              AND proposed_artwork.status = 'pending'),
             COALESCE(found.online = 1 OR found.best_json IS NOT NULL OR {online_steps}, 0),
             COALESCE(found.best_json IS NOT NULL, 0),
             {ANALYSED_SQL},
             EXISTS (SELECT 1 FROM beat_grid_user WHERE beat_grid_user.track_id = asset.track_id),
             (SELECT confidence FROM beat_grid_auto
              WHERE beat_grid_auto.audio_hash = asset.audio_hash),
             EXISTS (SELECT 1 FROM asset other
                     WHERE other.track_id = asset.track_id AND other.id <> asset.id
                       AND other.included = 1 AND other.missing_since IS NULL)
                 OR EXISTS (SELECT 1 FROM asset other
                            WHERE other.audio_hash = asset.audio_hash AND other.id <> asset.id
                              AND other.included = 1 AND other.missing_since IS NULL),
             {missing_tags}
         FROM asset
         LEFT JOIN track_identification found ON found.track_id = asset.track_id
         WHERE asset.track_id IN (SELECT track_id FROM ready_stale)"
    )
}

/// The column of [`facts_sql`] where the missing tags start.
const FIRST_MISSING_TAG: usize = 10;

impl Database {
    /// The connection, with every track's Ready status up to date.
    pub(crate) fn settled(&self) -> Result<&Connection, DbError> {
        let stale: bool = self
            .connection
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM ready_stale)")?
            .query_row([], |row| row.get(0))?;
        if stale {
            settle(&self.connection)?;
        }
        Ok(&self.connection)
    }

    /// The look-up stage of every track in the library.
    pub fn prep_stages(&self) -> Result<HashMap<i64, PrepStage>, DbError> {
        self.settled()?
            .prepare_cached("SELECT track_id, tag_stage FROM asset WHERE included = 1")?
            .query_map([], |row| Ok((row.get(0)?, row.get::<_, u8>(1)?)))?
            .map(|row| {
                let (track_id, rank) = row?;
                Ok((track_id, parse_stage(rank)?))
            })
            .collect()
    }
}

pub(crate) fn parse_stage(rank: u8) -> Result<PrepStage, DbError> {
    PrepStage::from_rank(rank).ok_or_else(|| DbError::UnknownName {
        column: "asset.tag_stage",
        name: rank.to_string(),
    })
}

fn settle(connection: &Connection) -> Result<(), DbError> {
    let tx = connection.unchecked_transaction()?;
    {
        let mut read = tx.prepare_cached(&facts_sql())?;
        let mut write = tx.prepare_cached(
            "UPDATE asset SET ready = ?2, tag_stage = ?3
             WHERE id = ?1 AND (ready <> ?2 OR tag_stage <> ?3)",
        )?;
        let files: Vec<(i64, ReadyFacts)> = read
            .query_map([], |row| {
                let confirmed: bool = row.get(7)?;
                let confidence: Option<f64> = row.get(8)?;
                let mut missing_tags = Vec::new();
                for (index, tag) in NOTICED_TAGS.into_iter().enumerate() {
                    if row.get(FIRST_MISSING_TAG + index)? {
                        missing_tags.push(tag);
                    }
                }
                Ok((
                    row.get(0)?,
                    ReadyFacts {
                        missing_file: row.get(1)?,
                        quality_problem: row.get(2)?,
                        tags: PrepStage::of(row.get(3)?, row.get(4)?, row.get(5)?),
                        missing_tags,
                        analysed: row.get(6)?,
                        grid: if confirmed {
                            Some(AnalysisProvenance::ConfirmedByUser)
                        } else {
                            confidence.map(|value| AnalysisProvenance::Estimated {
                                confidence: value as f32,
                            })
                        },
                        duplicate: row.get(9)?,
                    },
                ))
            })?
            .collect::<Result<_, _>>()?;
        for (asset_id, facts) in files {
            write.execute(params![asset_id, facts.status().rank(), facts.tags.rank()])?;
        }
        tx.execute("DELETE FROM ready_stale", [])?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use resonance_core::filter::parse_command;
    use resonance_core::library::{AudioFormat, ScannedFile};
    use resonance_core::ready::ReadyStatus::{self, *};
    use resonance_core::search::{SortDirection, TrackQuery, TrackSortField};

    use super::*;

    /// Three analysed, fully tagged tracks with nothing left to do, as tracks and assets 1 to 3.
    fn ready_library() -> Database {
        let mut db = Database::open_in_memory().expect("db");
        let source = db.source("music").expect("source");
        let files: Vec<ScannedFile> = ["a.flac", "b.flac", "c.flac"]
            .into_iter()
            .map(|path| ScannedFile {
                path: path.to_owned(),
                size_bytes: 1,
                modified_ns: 1,
                format: AudioFormat::Flac,
                audio: None,
                tags: NOTICED_TAGS
                    .into_iter()
                    .map(|tag| (tag, "2024".to_owned()))
                    .collect(),
            })
            .collect();
        db.record_scan(source, &files).expect("scan");
        assert_eq!(statuses(&db), [NeedsAnalysis; 3]);
        run(
            &db,
            "UPDATE asset SET audio_hash = CAST(zeroblob(31) || char(id) AS BLOB);
             INSERT INTO analysis_run
                 (audio_hash, analyser, version, param_hash, status, completed_ns)
             SELECT audio_hash, 'phrases', '1', zeroblob(32), 'done', 1 FROM asset;
             INSERT INTO beat_grid_auto (audio_hash, bpm, beats, first_downbeat, confidence)
             SELECT audio_hash, 124.0, zeroblob(16), 0, 0.9 FROM asset;",
        );
        assert_eq!(statuses(&db), [Ready; 3]);
        db
    }

    fn run(db: &Database, sql: &str) {
        db.connection.execute_batch(sql).expect("sql");
    }

    fn statuses(db: &Database) -> Vec<ReadyStatus> {
        db.tracks()
            .expect("tracks")
            .into_iter()
            .map(|track| track.ready)
            .collect()
    }

    #[test]
    fn every_noticed_tag_has_a_column_to_test() {
        for tag in NOTICED_TAGS {
            assert_ne!(missing_tag_sql(tag), "0", "{tag:?}");
        }
    }

    #[test]
    fn each_thing_that_holds_a_track_back_shows_and_clears() {
        let db = ready_library();
        for (change, shown, undo) in [
            (
                "UPDATE asset SET missing_since = 5 WHERE id = 1",
                MissingFile,
                "UPDATE asset SET missing_since = NULL WHERE id = 1",
            ),
            (
                "INSERT INTO quality_flag VALUES (1, 'damaged', 'confirmed', 'x')",
                QualityProblem,
                "DELETE FROM quality_flag",
            ),
            (
                "INSERT INTO quality_flag VALUES (1, 'clipping', 'confirmed', 'x')",
                Ready,
                "DELETE FROM quality_flag",
            ),
            (
                "UPDATE asset SET tag_label = NULL WHERE id = 1",
                NeedsTags,
                "UPDATE asset SET tag_label = 'x' WHERE id = 1",
            ),
            (
                "DELETE FROM beat_grid_auto WHERE audio_hash =
                     (SELECT audio_hash FROM asset WHERE id = 1)",
                CheckGrid,
                "INSERT INTO beat_grid_auto (audio_hash, bpm, beats, first_downbeat, confidence)
                 SELECT audio_hash, 124.0, zeroblob(16), 0, 0.5 FROM asset WHERE id = 1;
                 UPDATE beat_grid_auto SET confidence = 0.9",
            ),
            (
                "UPDATE beat_grid_auto SET confidence = 0.5 WHERE audio_hash =
                     (SELECT audio_hash FROM asset WHERE id = 1)",
                CheckGrid,
                "INSERT INTO beat_grid_user (track_id, bpm, beats, first_downbeat, edited_ns)
                 VALUES (1, 124.0, zeroblob(16), 0, 1)",
            ),
        ] {
            run(&db, change);
            assert_eq!(statuses(&db), [shown, Ready, Ready], "{change}");
            run(&db, undo);
            assert_eq!(statuses(&db), [Ready; 3], "{undo}");
        }
    }

    #[test]
    fn suggestions_from_a_match_need_tags_until_they_are_settled() {
        let db = ready_library();
        run(
            &db,
            "INSERT INTO track_identification (track_id, online, audio_matched, known_json,
                 best_json, steps_json, updated_ns)
             VALUES (1, 1, 0, '{}', '{}', '[]', 1)",
        );
        assert_eq!(statuses(&db), [Ready; 3]);
        assert_eq!(db.prep_stages().expect("stages")[&1], PrepStage::Done);
        run(
            &db,
            "INSERT INTO proposed_tag
             VALUES (1, 'label', 'Other', 'discogs', 0.9, 0, 'pending', 1)",
        );
        assert_eq!(statuses(&db)[0], NeedsTags);
        assert_eq!(db.prep_stages().expect("stages")[&1], PrepStage::Review);
        run(&db, "UPDATE proposed_tag SET status = 'skipped'");
        assert_eq!(statuses(&db)[0], Ready);
        run(&db, "UPDATE proposed_tag SET status = 'pending'");
        assert_eq!(statuses(&db)[0], NeedsTags);
        run(
            &db,
            "INSERT INTO user_tag VALUES (1, 'label', 'Mine', 1, 1)",
        );
        assert_eq!(statuses(&db)[0], Ready, "the user's own value stands");
    }

    #[test]
    fn tag_modes_pills_split_on_the_look_up_stage() {
        use resonance_core::search::FilterPill;

        let db = ready_library();
        run(
            &db,
            "INSERT INTO track_identification (track_id, online, audio_matched, known_json,
                 best_json, steps_json, updated_ns)
             VALUES (1, 1, 0, '{}', '{}', '[]', 1), (2, 1, 0, '{}', NULL, '[]', 1);
             INSERT INTO proposed_tag
             VALUES (1, 'label', 'Other', 'discogs', 0.9, 0, 'pending', 1);",
        );
        let ids = |pill| -> Vec<i64> {
            let query = TrackQuery {
                pill,
                ..TrackQuery::default()
            };
            db.query_tracks_page(&query, 0, 10)
                .expect("page")
                .into_iter()
                .map(|track| track.track_id)
                .collect()
        };
        assert_eq!(ids(FilterPill::ToReview), [1]);
        assert_eq!(ids(FilterPill::NoMatch), [2]);
        assert_eq!(ids(FilterPill::NotLookedUp), [3]);
        run(&db, "UPDATE proposed_tag SET status = 'skipped'");
        assert_eq!(ids(FilterPill::TagsDone), [1]);
    }

    #[test]
    fn two_files_of_one_recording_are_duplicates_until_one_goes() {
        let db = ready_library();
        run(
            &db,
            "UPDATE asset SET audio_hash = (SELECT audio_hash FROM asset WHERE id = 2)
             WHERE id = 1",
        );
        assert_eq!(statuses(&db), [Duplicate, Duplicate, Ready]);
        run(&db, "UPDATE asset SET missing_since = 5 WHERE id = 2");
        assert_eq!(statuses(&db), [Ready, MissingFile, Ready]);
        run(&db, "UPDATE asset SET missing_since = NULL WHERE id = 2");
        assert_eq!(statuses(&db), [Duplicate, Duplicate, Ready]);
        run(&db, "UPDATE asset SET included = 0 WHERE id = 2");
        assert_eq!(statuses(&db), [Ready, Ready]);
    }

    #[test]
    fn the_table_sorts_worst_first_and_filters_on_the_status() {
        let db = ready_library();
        run(
            &db,
            "UPDATE asset SET tag_label = NULL WHERE id = 2;
             UPDATE asset SET missing_since = 5 WHERE id = 3;",
        );
        let ids = |query: &TrackQuery| db.query_track_ids(query, 0, None).expect("ids");
        let mut query = TrackQuery {
            sort: TrackSortField::Ready,
            ..TrackQuery::default()
        };
        assert_eq!(ids(&query), [3, 2, 1]);
        let plan = db.explain_track_query(&query, 0, 200).expect("plan");
        assert!(
            plan.iter()
                .any(|step| step.contains("asset_included_ready"))
                && !plan.iter().any(|step| step.contains("TEMP B-TREE")),
            "{plan:?}"
        );
        query.direction = SortDirection::Desc;
        assert_eq!(ids(&query), [1, 2, 3]);

        let filtered = |text: &str| {
            let query = TrackQuery {
                filters: vec![parse_command(text).expect("filter")],
                ..TrackQuery::default()
            };
            assert_eq!(
                db.query_track_count(&query).expect("count") as usize,
                ids(&query).len()
            );
            ids(&query)
        };
        assert_eq!(filtered("/not ready"), [2, 3]);
        assert_eq!(filtered("/ready"), [1]);
        assert_eq!(filtered("/ready needs tags, missing file"), [2, 3]);
    }

    #[test]
    fn an_older_library_gets_its_statuses_and_the_column() {
        let connection = Connection::open_in_memory().expect("db");
        for migration in &crate::MIGRATIONS[..34] {
            connection.execute_batch(migration).expect("migration");
        }
        connection
            .pragma_update(None, "user_version", 34)
            .expect("version");
        connection
            .execute_batch(
                "INSERT INTO source (id, folder) VALUES (1, 'music');
                 INSERT INTO track (id) VALUES (1);
                 INSERT INTO asset (id, track_id, source_id, path, size_bytes, modified_ns, format)
                     VALUES (1, 1, 1, 'a.mp3', 1, 1, 'mp3');
                 INSERT INTO table_column (position, column_id, chosen)
                     VALUES (0, 'title', 0), (1, 'genre', 1);",
            )
            .expect("rows");
        let db = Database::prepared(connection).expect("migrates");
        assert_eq!(statuses(&db), [NeedsTags]);
        let columns: Vec<String> = db
            .table_layout()
            .expect("layout")
            .columns
            .iter()
            .map(|shown| shown.column.id())
            .collect();
        assert_eq!(columns, ["title", "genre", "ready"]);
    }
}
