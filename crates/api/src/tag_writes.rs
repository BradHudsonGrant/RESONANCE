use resonance_core::journal::{OperationKind, OperationState};
use resonance_core::write_rule::WriteRule;
use resonance_db::{Database, StoredOperation};
use resonance_library::write_tags::{
    self, PlannedFile, TagWriteError, apply_tag_writes, preview_tag_save, preview_tag_writes,
    save_tags, undo_operation,
};

use crate::Api;
use crate::command::{
    AcceptedTagWriteReport, BatchTagTool, FailedTagWrite, FieldChange, FileTagWrite,
    JournalOperation, OperationKindName, OperationStateName, SaveReview, TagName, TagSave,
    TagWriteReport, TagWriteSettings, UndoReport, WriteRuleName,
};
use crate::error::ApiError;
use crate::staging::{fields_of, tag_name};

const MAX_RECENT_OPERATIONS: u32 = 200;

fn ms(ns: i64) -> i64 {
    ns / 1_000_000
}

pub(crate) fn journal_operation(operation: StoredOperation) -> JournalOperation {
    JournalOperation {
        id: operation.id,
        kind: match operation.kind {
            OperationKind::WriteTags => OperationKindName::WriteTags,
            OperationKind::RenameFiles => OperationKindName::RenameFiles,
            OperationKind::DeleteFiles => OperationKindName::DeleteFiles,
            OperationKind::DeleteFilesForGood => OperationKindName::DeleteFilesForGood,
            OperationKind::ReplaceFile => OperationKindName::ReplaceFile,
            OperationKind::AddFile => OperationKindName::AddFile,
            OperationKind::UpdatePlaylist => OperationKindName::UpdatePlaylist,
            OperationKind::KeepCopy => OperationKindName::KeepCopy,
            OperationKind::EditPlaylists => OperationKindName::EditPlaylists,
        },
        state: match operation.state {
            OperationState::Pending => OperationStateName::Pending,
            OperationState::Executing => OperationStateName::Executing,
            OperationState::Applied => OperationStateName::Applied,
            OperationState::Failed => OperationStateName::Failed,
            OperationState::Undone => OperationStateName::Undone,
            OperationState::RolledBack => OperationStateName::RolledBack,
        },
        can_undo: operation.kind.can_undo(operation.state),
        recovery: operation.recovery,
        summary: operation.summary,
        created_ms: ms(operation.created_ns),
        applied_ms: operation.applied_ns.map(ms),
        undone_ms: operation.undone_ns.map(ms),
    }
}

fn file_tag_write(file: PlannedFile) -> FileTagWrite {
    FileTagWrite {
        track_id: file.target.track_id,
        path: file.full_path.display().to_string(),
        fields: file
            .writes
            .into_iter()
            .map(|write| FieldChange {
                field: tag_name(write.field),
                from: write.from,
                to: write.to,
            })
            .collect(),
        cover: file.target.artwork.is_some(),
        blocked: file.blocked.map(|problem| problem.to_string()),
    }
}

fn api_error(error: TagWriteError) -> ApiError {
    match error {
        TagWriteError::Database(resonance_db::DbError::DecisionChanged) => {
            ApiError::invalid_input(error)
        }
        TagWriteError::Database(source) => ApiError::library_unreadable(source),
        TagWriteError::Journal(_) => ApiError::internal(error),
        _ => ApiError::invalid_input(error),
    }
}

fn described(library: &Database) -> Result<TagWriteSettings, ApiError> {
    let settings = || {
        Ok(TagWriteSettings {
            rule: match library.write_rule()? {
                WriteRule::Always => WriteRuleName::Always,
                WriteRule::Ask => WriteRuleName::Ask,
            },
            waiting_tracks: library.count_unwritten_tracks()?,
            list_waiting: library.should_list_waiting_edits()?,
        })
    };
    settings().map_err(|error: resonance_db::DbError| ApiError::library_unreadable(error))
}

impl Api {
    pub(crate) fn preview_tag_writes(
        &self,
        track_ids: &[i64],
    ) -> Result<Vec<FileTagWrite>, ApiError> {
        let planned = preview_tag_writes(&self.locked_library(), track_ids)
            .map_err(ApiError::library_unreadable)?;
        Ok(planned.into_iter().map(file_tag_write).collect())
    }

    pub(crate) fn apply_tag_writes(&self, track_ids: &[i64]) -> Result<TagWriteReport, ApiError> {
        let report = apply_tag_writes(&self.core.library, track_ids).map_err(api_error)?;
        Ok(self.tag_write_report(report))
    }

    pub(crate) fn accept_and_write(
        &self,
        track_ids: &[i64],
        fields: Option<&[TagName]>,
        include_artwork: bool,
        expected_review: Option<&str>,
    ) -> Result<AcceptedTagWriteReport, ApiError> {
        if track_ids.is_empty() {
            return Err(ApiError::invalid_input("Select at least one track."));
        }
        if expected_review.is_some() && track_ids.len() != 1 {
            return Err(ApiError::invalid_input(
                "A reviewed selection needs one track.",
            ));
        }
        let fields = fields.map(fields_of);
        self.save(
            track_ids,
            &write_tags::TagSave::Suggestions {
                fields: fields.as_deref(),
                include_artwork,
                expected_review,
            },
        )
    }

    pub(crate) fn apply_batch_tag(
        &self,
        track_ids: &[i64],
        tool: BatchTagTool,
    ) -> Result<AcceptedTagWriteReport, ApiError> {
        let edits = self.batch_tag_edits(track_ids, tool)?;
        self.save(track_ids, &write_tags::TagSave::Edits(&edits))
    }

    pub(crate) fn set_track_artwork(
        &self,
        track_id: i64,
        image_base64: &str,
    ) -> Result<AcceptedTagWriteReport, ApiError> {
        let picture = self.store_picture(image_base64)?;
        self.save(&[track_id], &write_tags::TagSave::Cover(&picture))
    }

    /// What a save would change, when the user's rule is to see it first.
    pub(crate) fn review_save(
        &self,
        track_ids: &[i64],
        save: TagSave,
    ) -> Result<SaveReview, ApiError> {
        let rule = self
            .locked_library()
            .write_rule()
            .map_err(ApiError::library_unreadable)?;
        if rule == WriteRule::Always {
            return Ok(SaveReview {
                ask: false,
                files: Vec::new(),
            });
        }
        let preview = |save: &write_tags::TagSave<'_>| {
            preview_tag_save(&self.locked_library(), track_ids, save)
                .map_err(ApiError::library_unreadable)
        };
        let planned = match save {
            TagSave::Suggestions {
                fields,
                include_artwork,
            } => {
                let fields = fields.as_deref().map(fields_of);
                preview(&write_tags::TagSave::Suggestions {
                    fields: fields.as_deref(),
                    include_artwork,
                    expected_review: None,
                })
            }
            TagSave::Edits { tool } => {
                let edits = self.batch_tag_edits(track_ids, tool)?;
                preview(&write_tags::TagSave::Edits(&edits))
            }
            TagSave::Cover { image_base64 } => {
                let picture = self.store_picture(&image_base64)?;
                preview(&write_tags::TagSave::Cover(&picture))
            }
        }?;
        Ok(SaveReview {
            ask: rule.asks(planned.len()),
            files: planned.into_iter().map(file_tag_write).collect(),
        })
    }

    pub(crate) fn tag_write_settings(&self) -> Result<TagWriteSettings, ApiError> {
        described(&self.locked_library())
    }

    pub(crate) fn set_tag_write_rule(
        &self,
        rule: WriteRuleName,
    ) -> Result<TagWriteSettings, ApiError> {
        let mut library = self.locked_library();
        library
            .save_write_rule(match rule {
                WriteRuleName::Always => WriteRule::Always,
                WriteRuleName::Ask => WriteRule::Ask,
            })
            .map_err(ApiError::library_unreadable)?;
        described(&library)
    }

    pub(crate) fn waiting_edits_listed(&self) -> Result<TagWriteSettings, ApiError> {
        let mut library = self.locked_library();
        library
            .waiting_edits_listed()
            .map_err(ApiError::library_unreadable)?;
        described(&library)
    }

    fn save(
        &self,
        track_ids: &[i64],
        save: &write_tags::TagSave<'_>,
    ) -> Result<AcceptedTagWriteReport, ApiError> {
        let report = save_tags(&self.core.library, track_ids, save).map_err(api_error)?;
        Ok(AcceptedTagWriteReport {
            library_fields: report.library_fields,
            reverted_fields: report.reverted_fields,
            files: self.tag_write_report(report),
        })
    }

    fn tag_write_report(&self, report: write_tags::TagWriteReport) -> TagWriteReport {
        if report.operation_id.is_some() {
            self.library_edited();
        }
        TagWriteReport {
            operation_id: report.operation_id,
            written: report.written,
            failed: report
                .failed
                .into_iter()
                .map(|failed| FailedTagWrite {
                    track_id: failed.track_id,
                    path: failed.path.display().to_string(),
                    reason: failed.problem.to_string(),
                })
                .collect(),
        }
    }

    pub(crate) fn recent_operations(&self, limit: u32) -> Result<Vec<JournalOperation>, ApiError> {
        let operations = self
            .locked_library()
            .recent_operations(limit.min(MAX_RECENT_OPERATIONS))
            .map_err(ApiError::library_unreadable)?;
        Ok(operations.into_iter().map(journal_operation).collect())
    }

    pub(crate) fn undo_operation(&self, operation_id: i64) -> Result<UndoReport, ApiError> {
        let kind = self
            .locked_library()
            .operation(operation_id)
            .map_err(ApiError::library_unreadable)?
            .map(|operation| operation.kind);
        match kind {
            Some(OperationKind::RenameFiles) => return self.undo_rename(operation_id),
            Some(
                OperationKind::DeleteFiles
                | OperationKind::DeleteFilesForGood
                | OperationKind::KeepCopy,
            ) => {
                return self.undo_delete(operation_id);
            }
            Some(OperationKind::ReplaceFile | OperationKind::AddFile) => {
                return self.undo_replacement(operation_id);
            }
            Some(OperationKind::UpdatePlaylist) => return self.undo_playlist_update(operation_id),
            Some(OperationKind::EditPlaylists) => return self.undo_playlist_edit(operation_id),
            _ => {}
        }
        let write_tags::UndoReport {
            operation,
            restored,
        } = undo_operation(&self.core.library, operation_id).map_err(api_error)?;
        self.library_edited();
        Ok(UndoReport {
            operation: journal_operation(operation),
            restored,
        })
    }
}
