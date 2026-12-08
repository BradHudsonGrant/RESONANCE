use crate::analysis_stage::AnalysisStage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobTier {
    Scan = 0,
    BackgroundCpu = 1,
    Heavy = 2,
    OnDemand = 3,
}

impl JobTier {
    pub const fn from_raw(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Scan),
            1 => Some(Self::BackgroundCpu),
            2 => Some(Self::Heavy),
            3 => Some(Self::OnDemand),
            _ => None,
        }
    }

    pub const fn raw(self) -> i64 {
        self as i64
    }

    /// Background CPU and GPU jobs pause while Mix decks are playing so audio and 240 Hz
    /// waveforms never contend for CPU or disk.
    pub const fn backs_off_for_mix(self) -> bool {
        matches!(self, Self::BackgroundCpu | Self::Heavy)
    }

    pub const fn is_interactive(self) -> bool {
        matches!(self, Self::Scan | Self::OnDemand)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    pub const fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }

    pub const fn is_finished(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub const fn can_cancel(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }

    /// Only a job that has not finished can be paused or resumed.
    pub const fn can_pause(self) -> bool {
        self.is_active()
    }

    pub const fn can_retry(self) -> bool {
        matches!(self, Self::Failed | Self::Cancelled)
    }
}

pub const JOB_KIND_SCAN_SOURCE: &str = "scan_source";
pub const JOB_KIND_IDENTIFY_LIBRARY: &str = "identify_library";
pub const JOB_KIND_IDENTIFY_ONLINE: &str = "identify_online";
pub const JOB_KIND_RENAME_FILES: &str = "rename_files";
pub const JOB_KIND_ANALYSE_LIBRARY: &str = "analyse_library";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJob {
    pub kind: String,
    pub tier: JobTier,
    pub label: String,
    pub payload_json: String,
    pub total_items: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: i64,
    pub kind: String,
    pub tier: JobTier,
    pub status: JobStatus,
    pub label: String,
    pub payload_json: String,
    pub done_items: u64,
    pub total_items: Option<u64>,
    pub error_message: Option<String>,
    pub created_ns: i64,
    pub started_ns: Option<i64>,
    pub finished_ns: Option<i64>,
    /// The user paused it. A paused job is not started, and a running one waits.
    pub paused: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobsSnapshot {
    pub active: Vec<Job>,
    pub recent: Vec<Job>,
}

/// Why a job that has not finished is not moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobHold {
    Queued,
    Paused,
    Mix,
}

/// What the activity line says about a job that has not finished, such as
/// `Analysing 12 of 340 · Night Drive · Finding beats`. `analysing` is the title of the track an
/// analysis is on and the stage it has reached.
pub fn running_line(
    job: &Job,
    analysing: Option<(&str, AnalysisStage)>,
    hold: Option<JobHold>,
) -> String {
    let doing = match job.kind.as_str() {
        JOB_KIND_IDENTIFY_ONLINE => "Looking up tags",
        JOB_KIND_RENAME_FILES => "Renaming files",
        JOB_KIND_ANALYSE_LIBRARY => "Analysing",
        // The folder's name is in a scan's label.
        _ => job.label.as_str(),
    };
    let total = job.total_items.unwrap_or(0);
    let mut line = doing.to_owned();
    if total > 0 {
        // An analysis names the track it is on, so a job of 1 track doesn't start at 0.
        let at = if job.kind == JOB_KIND_ANALYSE_LIBRARY {
            job.done_items + 1
        } else {
            job.done_items
        };
        line.push_str(&format!(
            " {} of {}",
            grouped(at.min(total)),
            grouped(total)
        ));
    }
    let detail = match hold {
        Some(JobHold::Queued) => Some("Waiting"),
        Some(JobHold::Paused) => Some("Paused"),
        Some(JobHold::Mix) => Some("Paused while a deck plays"),
        None => analysing.map(|(_, stage)| stage.label()),
    };
    for part in [analysing.map(|(title, _)| title), detail]
        .into_iter()
        .flatten()
    {
        line.push_str(" · ");
        line.push_str(part);
    }
    line
}

/// What the activity line says once a job has finished.
pub fn finished_line(job: &Job) -> String {
    let count = |one: &str, many: &str| {
        let noun = if job.done_items == 1 { one } else { many };
        format!("{} {noun}", grouped(job.done_items))
    };
    match job.status {
        JobStatus::Failed => format!(
            "{} failed: {}",
            job.label,
            job.error_message
                .as_deref()
                .unwrap_or("no reason was given")
        ),
        JobStatus::Cancelled => format!("{} was cancelled", job.label),
        _ => match job.kind.as_str() {
            JOB_KIND_IDENTIFY_ONLINE => {
                format!("Looked up tags for {}", count("track", "tracks"))
            }
            JOB_KIND_RENAME_FILES => format!("Renamed {}", count("file", "files")),
            JOB_KIND_ANALYSE_LIBRARY => format!("Analysed {}", count("track", "tracks")),
            JOB_KIND_IDENTIFY_LIBRARY => format!("Read {}", count("new track", "new tracks")),
            _ => format!("{} finished", job.label),
        },
    }
}

/// `12846` as `12,846`.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(kind: &str, label: &str, done_items: u64, total_items: Option<u64>) -> Job {
        Job {
            id: 1,
            kind: kind.to_owned(),
            tier: JobTier::BackgroundCpu,
            status: JobStatus::Running,
            label: label.to_owned(),
            payload_json: String::new(),
            done_items,
            total_items,
            error_message: None,
            created_ns: 0,
            started_ns: None,
            finished_ns: None,
            paused: false,
        }
    }

    #[test]
    fn a_running_job_says_what_it_is_doing_and_how_far_it_is() {
        let analysis = job(
            JOB_KIND_ANALYSE_LIBRARY,
            "Analyse 340 tracks",
            11,
            Some(340),
        );
        assert_eq!(
            running_line(&analysis, Some(("Night Drive", AnalysisStage::Beats)), None),
            "Analysing 12 of 340 · Night Drive · Finding beats"
        );
        assert_eq!(
            running_line(
                &analysis,
                Some(("Night Drive", AnalysisStage::Beats)),
                Some(JobHold::Paused)
            ),
            "Analysing 12 of 340 · Night Drive · Paused"
        );
        let last = job(JOB_KIND_ANALYSE_LIBRARY, "Analyse 1 track", 1, Some(1));
        assert_eq!(running_line(&last, None, None), "Analysing 1 of 1");

        let reading = job(
            JOB_KIND_IDENTIFY_LIBRARY,
            "Reading new tracks",
            1_200,
            Some(100_000),
        );
        assert_eq!(
            running_line(&reading, None, None),
            "Reading new tracks 1,200 of 100,000"
        );
        let scan = job(JOB_KIND_SCAN_SOURCE, "Reading Warehouse", 0, None);
        assert_eq!(
            running_line(&scan, None, Some(JobHold::Queued)),
            "Reading Warehouse · Waiting"
        );
    }

    #[test]
    fn a_finished_job_says_what_happened() {
        let mut done = job(JOB_KIND_ANALYSE_LIBRARY, "Analyse 3 tracks", 3, Some(3));
        done.status = JobStatus::Completed;
        assert_eq!(finished_line(&done), "Analysed 3 tracks");
        done.kind = JOB_KIND_IDENTIFY_ONLINE.to_owned();
        done.done_items = 1;
        assert_eq!(finished_line(&done), "Looked up tags for 1 track");
        done.status = JobStatus::Cancelled;
        assert_eq!(finished_line(&done), "Analyse 3 tracks was cancelled");
        done.status = JobStatus::Failed;
        done.error_message = Some("The model could not be opened.".to_owned());
        assert_eq!(
            finished_line(&done),
            "Analyse 3 tracks failed: The model could not be opened."
        );
    }

    #[test]
    fn tier_round_trips_and_marks_mix_backoff_lanes() {
        for (raw, tier, interactive, backoff) in [
            (0, JobTier::Scan, true, false),
            (1, JobTier::BackgroundCpu, false, true),
            (2, JobTier::Heavy, false, true),
            (3, JobTier::OnDemand, true, false),
        ] {
            assert_eq!(JobTier::from_raw(raw), Some(tier));
            assert_eq!(tier.raw(), raw);
            assert_eq!(tier.is_interactive(), interactive);
            assert_eq!(tier.backs_off_for_mix(), backoff);
        }
        assert_eq!(JobTier::from_raw(-1), None);
        assert_eq!(JobTier::from_raw(4), None);
    }

    #[test]
    fn status_round_trips_and_enforces_cancel_and_retry_states() {
        for status in [
            JobStatus::Queued,
            JobStatus::Running,
            JobStatus::Completed,
            JobStatus::Failed,
            JobStatus::Cancelled,
        ] {
            assert_eq!(JobStatus::from_name(status.name()), Some(status));
        }
        assert_eq!(JobStatus::from_name("unknown"), None);

        assert!(JobStatus::Queued.can_cancel());
        assert!(JobStatus::Running.can_cancel());
        assert!(!JobStatus::Completed.can_cancel());
        assert!(!JobStatus::Failed.can_cancel());
        assert!(!JobStatus::Cancelled.can_cancel());

        assert!(!JobStatus::Queued.can_retry());
        assert!(!JobStatus::Running.can_retry());
        assert!(!JobStatus::Completed.can_retry());
        assert!(JobStatus::Failed.can_retry());
        assert!(JobStatus::Cancelled.can_retry());
    }
}
