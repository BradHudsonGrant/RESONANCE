use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{PoisonError, Weak};
use std::time::{Duration, Instant};

use resonance_core::analysis_stage::{AnalysisStage, AnalysisStep, job_fraction};
use resonance_core::jobs::{
    JOB_KIND_ANALYSE_LIBRARY, JOB_KIND_IDENTIFY_LIBRARY, JOB_KIND_IDENTIFY_ONLINE,
    JOB_KIND_RENAME_FILES, JOB_KIND_SCAN_SOURCE, Job, JobHold, JobStatus, JobTier, NewJob,
    finished_line, running_line,
};
use resonance_jobs::{JobError, JobExecution, JobInterrupt, JobOutcome, JobRunner};
use resonance_library::identity::{
    AUDIO_DECODER_VERSION, apply_computed_identity_batch, compute_batch,
};
use resonance_library::scan::{ScanError, scan_chunked};
use resonance_library::watch::SourceWatcher;
use serde::{Deserialize, Serialize};

use crate::command::{
    ActivityJob, ActivityJobStatus, ActivityJobTier, ActivitySnapshot, ActivityStep, ScanReport,
    UnreadableFile,
};
use crate::error::ApiError;
use crate::identity::IDENTIFY_BATCH_SIZE;
use crate::tag_writes::journal_operation;
use crate::{Api, LibraryCore, REPORTED_UNREADABLE_FILES, reconcile_watchers_for};

const LIBRARY_PROGRESS_PUSH_INTERVAL: Duration = Duration::from_millis(100);
const MAX_STORED_SCAN_OUTCOMES: usize = 64;

#[derive(Debug, Serialize, Deserialize)]
struct ScanJobPayload {
    folder: String,
}

pub(crate) fn scan_source_job(folder: &Path) -> Result<NewJob, ApiError> {
    let payload_json = serde_json::to_string(&ScanJobPayload {
        folder: folder.to_string_lossy().into_owned(),
    })
    .map_err(ApiError::internal)?;
    Ok(NewJob {
        kind: JOB_KIND_SCAN_SOURCE.to_owned(),
        tier: JobTier::Scan,
        label: scan_job_label(folder),
        payload_json,
        total_items: None,
    })
}

pub(crate) fn identify_library_job(total_items: Option<u64>) -> NewJob {
    NewJob {
        kind: JOB_KIND_IDENTIFY_LIBRARY.to_owned(),
        tier: JobTier::BackgroundCpu,
        label: "Reading new tracks".to_owned(),
        payload_json: "{}".to_owned(),
        total_items,
    }
}

fn scan_job_label(folder: &Path) -> String {
    let name = folder
        .file_name()
        .and_then(|leaf| leaf.to_str())
        .map(str::trim)
        .filter(|leaf| !leaf.is_empty());
    match name {
        Some(leaf) => format!("Reading {leaf}"),
        None => format!("Reading {}", folder.display()),
    }
}

pub(crate) fn enqueue_identify_if_needed(core: &LibraryCore, jobs: &JobRunner) {
    let pending = {
        let library = core.library.lock().unwrap_or_else(PoisonError::into_inner);
        library
            .count_pending_identity_assets(AUDIO_DECODER_VERSION)
            .unwrap_or(0)
    };
    if pending > 0 {
        let _ = jobs.enqueue_coalesced(&identify_library_job(Some(pending)));
    }
}

pub(crate) fn execute_job(
    exec: &JobExecution<'_>,
    core: &Weak<LibraryCore>,
    watcher: &Weak<SourceWatcher>,
) -> JobOutcome {
    let Some(core) = core.upgrade() else {
        return JobOutcome::Interrupted;
    };
    match exec.job().kind.as_str() {
        JOB_KIND_SCAN_SOURCE => execute_scan_job(exec, &core, watcher),
        JOB_KIND_IDENTIFY_LIBRARY => execute_identify_job(exec, &core),
        JOB_KIND_IDENTIFY_ONLINE => crate::online::execute_identify_online_job(exec, &core),
        JOB_KIND_RENAME_FILES => crate::renames::execute_rename_job(exec, &core),
        JOB_KIND_ANALYSE_LIBRARY => crate::analysis::execute_analyse_job(exec, &core),
        other => JobOutcome::Failed(format!("Unknown job kind: {other}")),
    }
}

fn execute_scan_job(
    exec: &JobExecution<'_>,
    core: &LibraryCore,
    watcher: &Weak<SourceWatcher>,
) -> JobOutcome {
    let payload: ScanJobPayload = match serde_json::from_str(&exec.job().payload_json) {
        Ok(payload) => payload,
        Err(error) => {
            let api_error = ApiError::bad_request(error);
            store_scan_outcome(core, exec.job().id, Err(api_error.clone()));
            return JobOutcome::Failed(api_error.message);
        }
    };

    let folder = Path::new(&payload.folder);
    let own_files = core
        .own_files
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let mut last_library_push: Option<Instant> = None;

    let result = scan_chunked(
        &core.library,
        folder,
        &own_files,
        exec.abort_flag(),
        |progress| {
            let _ = exec.report_progress(progress.done_files, Some(progress.total_files));
            // A pause holds the scan between batches. Cancel and shutdown set the abort flag the
            // scan checks before its next batch, so the result needs no handling here.
            let _ = exec.wait_if_paused();
            if progress.wrote_changes && progress.done_files < progress.total_files {
                let now = Instant::now();
                let should_push = match last_library_push {
                    Some(previous)
                        if now.duration_since(previous) < LIBRARY_PROGRESS_PUSH_INTERVAL =>
                    {
                        false
                    }
                    _ => {
                        last_library_push = Some(now);
                        true
                    }
                };
                if should_push {
                    core.watch_revisions.send_modify(|revision| *revision += 1);
                }
            }
        },
    );

    match result {
        Ok(report) => {
            if let Some(watcher) = watcher.upgrade() {
                let library = core.library.lock().unwrap_or_else(PoisonError::into_inner);
                reconcile_watchers_for(core, &watcher, &library);
            }
            let found = report.found as u64;
            if report.added > 0 || report.changed > 0 {
                core.local_pass_dirty.store(true, Ordering::Release);
            }
            let library_changed =
                report.added > 0 || report.changed > 0 || report.missing_changed > 0;
            let command_report = to_command_scan_report(report);
            store_scan_outcome(core, exec.job().id, Ok(command_report));

            if library_changed && !exec.has_waiters() {
                core.watch_revisions.send_modify(|revision| *revision += 1);
            }
            if let Some(jobs) = core.jobs.get().and_then(Weak::upgrade) {
                enqueue_identify_if_needed(core, &jobs);
            }
            JobOutcome::Completed {
                done_items: found,
                total_items: Some(found),
            }
        }
        Err(ScanError::Cancelled) => {
            if exec.is_cancelled() {
                store_scan_outcome(
                    core,
                    exec.job().id,
                    Err(ApiError::scan_failed("The scan was cancelled")),
                );
                JobOutcome::Cancelled
            } else {
                JobOutcome::Interrupted
            }
        }
        Err(error) => {
            let api_error = ApiError::scan_failed(error);
            store_scan_outcome(core, exec.job().id, Err(api_error.clone()));
            JobOutcome::Failed(api_error.message)
        }
    }
}

fn execute_identify_job(exec: &JobExecution<'_>, core: &LibraryCore) -> JobOutcome {
    let mut remaining = {
        let library = core.library.lock().unwrap_or_else(PoisonError::into_inner);
        match library.count_pending_identity_assets(AUDIO_DECODER_VERSION) {
            Ok(count) => count,
            Err(error) => return JobOutcome::Failed(ApiError::library_unreadable(error).message),
        }
    };
    let mut total = remaining;
    let mut done = 0u64;
    let _ = exec.report_progress(0, Some(total));
    if total == 0 {
        return JobOutcome::Completed {
            done_items: 0,
            total_items: Some(0),
        };
    }

    let mut after_asset_id = 0i64;
    // A file that can't be read stays pending, so a pass over the queue ends with some left. It is
    // gone over again for files that joined it behind the pass, but only while it gets shorter.
    let mut left_by_last_pass: Option<u64> = None;
    let mut tried: HashSet<i64> = HashSet::new();

    loop {
        match exec.wait_if_paused() {
            Ok(()) => {}
            Err(JobInterrupt::Cancelled) => return JobOutcome::Cancelled,
            Err(JobInterrupt::Shutdown) => return JobOutcome::Interrupted,
        }

        let _pass = core
            .identify_pass
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match exec.check_interrupted() {
            Ok(()) => {}
            Err(JobInterrupt::Cancelled) => return JobOutcome::Cancelled,
            Err(JobInterrupt::Shutdown) => return JobOutcome::Interrupted,
        }

        let (batch, refreshed_remaining) = {
            let library = core.library.lock().unwrap_or_else(PoisonError::into_inner);
            let batch = match library.pending_identity_assets(
                after_asset_id,
                AUDIO_DECODER_VERSION,
                IDENTIFY_BATCH_SIZE,
            ) {
                Ok(batch) => batch,
                Err(error) => {
                    return JobOutcome::Failed(ApiError::library_unreadable(error).message);
                }
            };
            let refreshed = if batch.is_empty() {
                library
                    .count_pending_identity_assets(AUDIO_DECODER_VERSION)
                    .unwrap_or(0)
            } else {
                remaining
            };
            (batch, refreshed)
        };
        remaining = refreshed_remaining;

        let Some(last) = batch.last() else {
            if remaining > 0 && left_by_last_pass.is_none_or(|left| remaining < left) {
                left_by_last_pass = Some(remaining);
                after_asset_id = 0;
                continue;
            }
            return JobOutcome::Completed {
                done_items: done,
                total_items: Some(total.max(done)),
            };
        };
        after_asset_id = last.asset_id;
        if left_by_last_pass.is_none() {
            total = total.max(done.saturating_add(remaining));
        }
        remaining = remaining.saturating_sub(batch.len() as u64);

        let computed = compute_batch(&batch, Some(exec.abort_flag()));
        match exec.check_interrupted() {
            Ok(()) => {}
            Err(JobInterrupt::Cancelled) => return JobOutcome::Cancelled,
            Err(JobInterrupt::Shutdown) => return JobOutcome::Interrupted,
        }

        let batch_report = match apply_computed_identity_batch(&core.library, &batch, computed) {
            Ok(report) => report,
            Err(error) => return JobOutcome::Failed(ApiError::library_unreadable(error).message),
        };

        tried.extend(batch.iter().map(|asset| asset.asset_id));
        done = tried.len() as u64;
        total = total.max(done);
        let _ = exec.report_progress(done, Some(total));
        if batch_report.reconciled_moves > 0 {
            core.watch_revisions.send_modify(|revision| *revision += 1);
        }
    }
}

fn store_scan_outcome(core: &LibraryCore, job_id: i64, outcome: Result<ScanReport, ApiError>) {
    let mut outcomes = core
        .scan_outcomes
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    outcomes.insert(job_id, outcome);
    while outcomes.len() > MAX_STORED_SCAN_OUTCOMES {
        let Some(&oldest_id) = outcomes.keys().min() else {
            break;
        };
        outcomes.remove(&oldest_id);
    }
}

fn to_command_scan_report(report: resonance_library::scan::ScanReport) -> ScanReport {
    ScanReport {
        source_folder: report.source_folder,
        found: report.found,
        added: report.added,
        changed: report.changed,
        unchanged: report.unchanged,
        unreadable_count: report.unreadable.len(),
        unreadable: report
            .unreadable
            .into_iter()
            .take(REPORTED_UNREADABLE_FILES)
            .map(|file| UnreadableFile {
                path: file.path,
                reason: file.reason,
            })
            .collect(),
    }
}

pub(crate) fn job_api_error(error: JobError) -> ApiError {
    match error {
        JobError::Database(source) => ApiError::library_unreadable(source),
        JobError::NotFound { .. }
        | JobError::NotCancellable { .. }
        | JobError::NotRetryable { .. }
        | JobError::NotPausable { .. } => ApiError::invalid_input(error),
        JobError::Cancelled | JobError::Shutdown | JobError::Failed(_) => ApiError::internal(error),
    }
}

fn ns_to_ms(nanos: i64) -> i64 {
    nanos / 1_000_000
}

/// `step` is where an analysis is, with the title of the track it is on.
/// `step` is the track the activity line names, and `in_hand` the stage of every track the job
/// is on.
fn to_activity_job(
    job: Job,
    mix_live: bool,
    step: Option<(AnalysisStep, String)>,
    in_hand: &[AnalysisStage],
) -> ActivityJob {
    let paused_for_mix = mix_live
        && !job.paused
        && job.tier.backs_off_for_mix()
        && matches!(job.status, JobStatus::Queued | JobStatus::Running);
    let analysing = step
        .as_ref()
        .map(|(step, title)| (title.as_str(), step.stage));
    let shown_step = step.as_ref().map(|(step, _)| ActivityStep {
        track_id: step.track_id,
        label: step.stage.label().to_owned(),
        fraction: job_fraction(job.done_items, job.total_items.unwrap_or(0), in_hand),
    });
    let hold = if job.paused {
        Some(JobHold::Paused)
    } else if paused_for_mix {
        Some(JobHold::Mix)
    } else {
        (job.status == JobStatus::Queued).then_some(JobHold::Queued)
    };
    let line = if job.status.is_active() {
        running_line(&job, analysing, hold)
    } else {
        finished_line(&job)
    };
    ActivityJob {
        line,
        id: job.id,
        kind: job.kind,
        tier: match job.tier {
            JobTier::Scan => ActivityJobTier::Interactive,
            JobTier::BackgroundCpu => ActivityJobTier::Metadata,
            JobTier::Heavy => ActivityJobTier::Analysis,
            JobTier::OnDemand => ActivityJobTier::OnDemand,
        },
        status: match job.status {
            JobStatus::Queued => ActivityJobStatus::Queued,
            JobStatus::Running => ActivityJobStatus::Running,
            JobStatus::Completed => ActivityJobStatus::Completed,
            JobStatus::Failed => ActivityJobStatus::Failed,
            JobStatus::Cancelled => ActivityJobStatus::Cancelled,
        },
        label: job.label,
        done_items: job.done_items,
        total_items: job.total_items,
        error_message: job.error_message,
        paused_for_mix,
        paused: job.paused,
        created_ms: ns_to_ms(job.created_ns),
        started_ms: job.started_ns.map(ns_to_ms),
        finished_ms: job.finished_ns.map(ns_to_ms),
        step: shown_step,
    }
}

impl Api {
    pub(crate) fn run_scan_job(&self, folder: &Path) -> Result<ScanReport, ApiError> {
        let new_job = scan_source_job(folder)?;
        let (_queued, rx) = self
            .jobs
            .enqueue_coalesced_with_waiter(&new_job)
            .map_err(job_api_error)?;
        let finished = rx
            .recv()
            .map_err(|_| ApiError::internal("The scan job stopped before reporting a result."))?;

        let stored = self
            .core
            .scan_outcomes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&finished.id)
            .cloned();
        if let Some(result) = stored {
            return result;
        }
        match finished.status {
            JobStatus::Cancelled => Err(ApiError::scan_failed("The scan was cancelled")),
            JobStatus::Failed => Err(ApiError::scan_failed(
                finished
                    .error_message
                    .unwrap_or_else(|| "The scan failed".to_owned()),
            )),
            _ => Err(ApiError::internal(
                "The scan job completed without storing its report.",
            )),
        }
    }

    pub(crate) fn jobs_snapshot(&self) -> Result<ActivitySnapshot, ApiError> {
        let mix_live = self.jobs.is_mix_live();
        let snapshot = self.jobs.snapshot().map_err(job_api_error)?;
        let last_change = self
            .locked_library()
            .last_change()
            .map_err(ApiError::library_unreadable)?
            .map(journal_operation);
        Ok(ActivitySnapshot {
            last_change,
            active: snapshot
                .active
                .into_iter()
                .map(|job| {
                    let steps = self.core.analysis_steps(job.id);
                    let step = steps
                        .first()
                        .map(|step| {
                            self.shown_title(step.track_id)
                                .map(|title| Some((*step, title?)))
                        })
                        .transpose()?
                        .flatten();
                    let in_hand: Vec<AnalysisStage> = steps.iter().map(|step| step.stage).collect();
                    Ok(to_activity_job(job, mix_live, step, &in_hand))
                })
                .collect::<Result<_, ApiError>>()?,
            recent: snapshot
                .recent
                .into_iter()
                .map(|job| to_activity_job(job, mix_live, None, &[]))
                .collect(),
            mix_backoff_active: mix_live,
        })
    }

    /// The title the table shows, while the track is in the library.
    fn shown_title(&self, track_id: i64) -> Result<Option<String>, ApiError> {
        let row = self
            .locked_library()
            .track_by_id(track_id)
            .map_err(ApiError::library_unreadable)?;
        Ok(row.map(|row| crate::shown_file(&row).title().to_owned()))
    }

    pub(crate) fn cancel_job(&self, job_id: i64) -> Result<ActivitySnapshot, ApiError> {
        self.jobs.cancel(job_id).map_err(job_api_error)?;
        self.jobs_snapshot()
    }

    pub(crate) fn pause_job(&self, job_id: i64) -> Result<ActivitySnapshot, ApiError> {
        self.jobs.pause(job_id).map_err(job_api_error)?;
        self.jobs_snapshot()
    }

    pub(crate) fn resume_job(&self, job_id: i64) -> Result<ActivitySnapshot, ApiError> {
        self.jobs.resume(job_id).map_err(job_api_error)?;
        self.jobs_snapshot()
    }

    pub(crate) fn retry_job(&self, job_id: i64) -> Result<ActivitySnapshot, ApiError> {
        self.jobs.retry(job_id).map_err(job_api_error)?;
        self.jobs_snapshot()
    }

    pub(crate) fn clear_finished_jobs(&self) -> Result<ActivitySnapshot, ApiError> {
        self.jobs.clear_finished().map_err(job_api_error)?;
        self.jobs_snapshot()
    }
}

#[cfg(test)]
mod tests {
    use resonance_core::journal::{OperationKind, OperationState};
    use resonance_core::library::{AudioFormat, ScannedFile};
    use resonance_db::Database;

    use super::*;

    #[test]
    fn files_that_cannot_be_read_are_counted_once_and_the_job_ends() {
        let mut library = Database::open_in_memory().unwrap();
        let source = library.source("D:/Not There").unwrap();
        let files: Vec<_> = (0..40)
            .map(|index| ScannedFile {
                path: format!("{index}.mp3"),
                size_bytes: 1,
                modified_ns: 0,
                format: AudioFormat::Mp3,
                audio: None,
                tags: Vec::new(),
            })
            .collect();
        library.record_scan(source, &files).unwrap();
        let api = Api::new_silent(library);
        let (_, finished) = api
            .jobs
            .enqueue_coalesced_with_waiter(&identify_library_job(Some(40)))
            .unwrap();

        let job = finished.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(job.status, JobStatus::Completed);
        assert_eq!((job.done_items, job.total_items), (40, Some(40)));
    }

    #[test]
    fn the_snapshot_has_the_last_change_to_files() {
        let api = Api::new_silent(Database::open_in_memory().unwrap());
        assert_eq!(api.jobs_snapshot().unwrap().last_change, None);
        {
            let mut library = api.locked_library();
            let id = library
                .begin_operation(OperationKind::RenameFiles, "Renaming 1 file", "{}", "[]")
                .unwrap();
            library
                .finish_operation(id, OperationState::Applied, "Renamed 1 file")
                .unwrap();
        }
        let change = api.jobs_snapshot().unwrap().last_change.unwrap();
        assert_eq!(change.summary, "Renamed 1 file");
        assert!(change.can_undo);
    }
}
