use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::Duration;

use resonance_core::jobs::{
    JOB_KIND_IDENTIFY_LIBRARY, JOB_KIND_SCAN_SOURCE, JobStatus, JobTier, NewJob,
};
use resonance_db::Database;
use resonance_jobs::{JobError, JobInterrupt, JobOutcome, JobRunner};

#[test]
fn startup_recovers_interrupted_running_jobs_and_executes_them() {
    let mut raw_db = Database::open_in_memory().expect("db opens");
    let inserted = raw_db
        .enqueue_job(&NewJob {
            kind: JOB_KIND_SCAN_SOURCE.to_owned(),
            tier: JobTier::Scan,
            label: "Scan crashed folder".to_owned(),
            payload_json: r#"{"folder":"club"}"#.to_owned(),
            total_items: Some(10),
        })
        .expect("enqueues");
    let claimed = raw_db
        .claim_next_job(true)
        .expect("claims")
        .expect("job exists");
    assert_eq!(claimed.status, JobStatus::Running);

    let executed = Arc::new(AtomicUsize::new(0));
    let executed_clone = Arc::clone(&executed);
    let db = Arc::new(Mutex::new(raw_db));

    let runner = JobRunner::start(Arc::clone(&db), move |exec| {
        executed_clone.fetch_add(1, Ordering::SeqCst);
        let _ = exec.report_progress(10, Some(10));
        JobOutcome::Completed {
            done_items: 10,
            total_items: Some(10),
        }
    })
    .expect("runner starts");

    for _ in 0..100 {
        let snap = runner.snapshot().expect("snapshot reads");
        if snap.active.is_empty() && snap.recent.len() == 1 {
            assert_eq!(snap.recent[0].id, inserted.id);
            assert_eq!(snap.recent[0].status, JobStatus::Completed);
            assert_eq!(snap.recent[0].done_items, 10);
            assert_eq!(executed.load(Ordering::SeqCst), 1);
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("interrupted job did not recover and complete within timeout");
}

#[test]
fn coalesces_duplicate_queued_jobs_and_supports_cancel_retry_and_clear_finished() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let should_fail = Arc::new(AtomicUsize::new(1));
    let fail_flag = Arc::clone(&should_fail);

    let runner = JobRunner::start(Arc::clone(&db), move |exec| {
        if exec.job().kind == "slow_cancel" {
            for _ in 0..200 {
                if exec.check_interrupted().is_err() {
                    return JobOutcome::Cancelled;
                }
                thread::sleep(Duration::from_millis(5));
            }
            return JobOutcome::Completed {
                done_items: 1,
                total_items: Some(1),
            };
        }
        if fail_flag.fetch_sub(1, Ordering::SeqCst) > 0 {
            return JobOutcome::Failed("Folder disappeared".to_owned());
        }
        JobOutcome::Completed {
            done_items: 5,
            total_items: Some(5),
        }
    })
    .expect("runner starts");

    // Pause background lane via mix_live so queued background jobs coalesce deterministically.
    runner.set_mix_live(true);
    let identify_spec = NewJob {
        kind: JOB_KIND_IDENTIFY_LIBRARY.to_owned(),
        tier: JobTier::BackgroundCpu,
        label: "Identify tracks".to_owned(),
        payload_json: "{}".to_owned(),
        total_items: Some(4),
    };
    let (first_bg, first_inserted) = runner
        .enqueue_coalesced(&identify_spec)
        .expect("first enqueue");
    let (second_bg, second_inserted) = runner
        .enqueue_coalesced(&identify_spec)
        .expect("second enqueue coalesces");
    assert!(first_inserted);
    assert!(!second_inserted);
    assert_eq!(first_bg.id, second_bg.id);

    // Cancel the queued background job directly.
    let cancelled_queued = runner.cancel(first_bg.id).expect("queued cancel succeeds");
    assert_eq!(cancelled_queued.status, JobStatus::Cancelled);
    runner.set_mix_live(false);

    // Cancel an actively running job.
    let running_job = runner
        .enqueue(&NewJob {
            kind: "slow_cancel".to_owned(),
            tier: JobTier::Scan,
            label: "Slow scan".to_owned(),
            payload_json: "{}".to_owned(),
            total_items: Some(100),
        })
        .expect("slow job enqueues");
    for _ in 0..50 {
        let snap = runner.snapshot().expect("snapshot");
        if snap
            .active
            .iter()
            .any(|j| j.id == running_job.id && j.status == JobStatus::Running)
        {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    let cancelled_running = runner
        .cancel(running_job.id)
        .expect("running cancel succeeds");
    assert_eq!(cancelled_running.status, JobStatus::Cancelled);

    // Fail a job, then retry it to completion.
    let (_, fail_rx) = runner
        .enqueue_coalesced_with_waiter(&NewJob {
            kind: JOB_KIND_SCAN_SOURCE.to_owned(),
            tier: JobTier::Scan,
            label: "Scan missing".to_owned(),
            payload_json: r#"{"folder":"missing"}"#.to_owned(),
            total_items: None,
        })
        .expect("fail job enqueues");
    let failed = fail_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("failed job settles");
    assert_eq!(failed.status, JobStatus::Failed);
    assert_eq!(failed.error_message.as_deref(), Some("Folder disappeared"));
    assert!(matches!(
        runner.cancel(failed.id),
        Err(JobError::NotCancellable { .. })
    ));

    let retried = runner.retry(failed.id).expect("retry re-queues job");
    assert_eq!(retried.id, failed.id);
    for _ in 0..100 {
        let snap = runner.snapshot().expect("snapshot");
        if snap
            .recent
            .iter()
            .any(|j| j.id == failed.id && j.status == JobStatus::Completed)
        {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    let snap_before_clear = runner.snapshot().expect("snapshot");
    assert_eq!(snap_before_clear.recent.len(), 3);
    let cleared = runner.clear_finished().expect("clears finished");
    assert_eq!(cleared, 3);
    assert!(runner.snapshot().expect("snapshot").recent.is_empty());
}

#[test]
fn mix_live_pauses_running_tier1_work_and_resumes_when_mix_stops_while_tier0_runs() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let batch1_done = Arc::new(Barrier::new(2));
    let batch1_worker = Arc::clone(&batch1_done);
    let tier1_batches = Arc::new(AtomicUsize::new(0));
    let tier1_batches_worker = Arc::clone(&tier1_batches);

    let runner = JobRunner::start(Arc::clone(&db), move |exec| {
        if exec.job().tier == JobTier::Scan {
            return JobOutcome::Completed {
                done_items: 3,
                total_items: Some(3),
            };
        }
        // Batch 1
        if exec.wait_if_paused() == Err(JobInterrupt::Cancelled) {
            return JobOutcome::Cancelled;
        }
        tier1_batches_worker.fetch_add(1, Ordering::SeqCst);
        batch1_worker.wait();
        // Give test thread a moment to flip mix_live = true before batch 2 check.
        thread::sleep(Duration::from_millis(30));
        match exec.wait_if_paused() {
            Ok(()) => {}
            Err(JobInterrupt::Cancelled) => return JobOutcome::Cancelled,
            Err(JobInterrupt::Shutdown) => return JobOutcome::Interrupted,
        }
        tier1_batches_worker.fetch_add(1, Ordering::SeqCst);
        JobOutcome::Completed {
            done_items: 2,
            total_items: Some(2),
        }
    })
    .expect("runner starts");

    let (_, bg_rx) = runner
        .enqueue_coalesced_with_waiter(&NewJob {
            kind: JOB_KIND_IDENTIFY_LIBRARY.to_owned(),
            tier: JobTier::BackgroundCpu,
            label: "Identify library".to_owned(),
            payload_json: "{}".to_owned(),
            total_items: Some(2),
        })
        .expect("enqueues tier 1");

    batch1_done.wait();
    runner.set_mix_live(true);

    // Even while Mix is live and Tier 1 is paused mid-job, a Tier 0 scan still runs immediately!
    let (_, scan_rx) = runner
        .enqueue_coalesced_with_waiter(&NewJob {
            kind: JOB_KIND_SCAN_SOURCE.to_owned(),
            tier: JobTier::Scan,
            label: "Scan folder".to_owned(),
            payload_json: r#"{"folder":"live"}"#.to_owned(),
            total_items: Some(3),
        })
        .expect("enqueues tier 0");
    let scan_done = scan_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("tier 0 scan completes while mix is live");
    assert_eq!(scan_done.status, JobStatus::Completed);

    // Tier 1 remains paused on batch 1 while mix_live is true.
    thread::sleep(Duration::from_millis(80));
    assert_eq!(tier1_batches.load(Ordering::SeqCst), 1);

    // Stopping Mix resumes Tier 1 automatically.
    runner.set_mix_live(false);
    let bg_done = bg_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("tier 1 resumes and completes");
    assert_eq!(bg_done.status, JobStatus::Completed);
    assert_eq!(tier1_batches.load(Ordering::SeqCst), 2);
}

fn wait_for(runner: &JobRunner, what: &str, mut done: impl FnMut(&JobRunner) -> bool) {
    for _ in 0..400 {
        if done(runner) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("{what} did not happen in time");
}

fn job_status(runner: &JobRunner, job_id: i64) -> Option<JobStatus> {
    let snap = runner.snapshot().expect("snapshot reads");
    snap.active
        .iter()
        .chain(snap.recent.iter())
        .find(|job| job.id == job_id)
        .map(|job| job.status)
}

fn steps_job(label: &str, tier: JobTier) -> NewJob {
    NewJob {
        kind: "steps".to_owned(),
        tier,
        label: label.to_owned(),
        payload_json: format!(r#"{{"label":"{label}"}}"#),
        total_items: Some(50),
    }
}

/// Fifty steps, each waiting at `wait_if_paused` first, the way real jobs pause between files.
fn steps_runner(db: &Arc<Mutex<Database>>, steps: &Arc<AtomicUsize>) -> JobRunner {
    let steps = Arc::clone(steps);
    JobRunner::start(Arc::clone(db), move |exec| {
        for step in 0..50u64 {
            match exec.wait_if_paused() {
                Ok(()) => {}
                Err(JobInterrupt::Cancelled) => return JobOutcome::Cancelled,
                Err(JobInterrupt::Shutdown) => return JobOutcome::Interrupted,
            }
            steps.fetch_add(1, Ordering::SeqCst);
            let _ = exec.report_progress(step + 1, Some(50));
            thread::sleep(Duration::from_millis(5));
        }
        JobOutcome::Completed {
            done_items: 50,
            total_items: Some(50),
        }
    })
    .expect("runner starts")
}

#[test]
fn a_paused_running_job_waits_with_its_progress_and_resumes() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let steps = Arc::new(AtomicUsize::new(0));
    let runner = steps_runner(&db, &steps);
    let job = runner
        .enqueue(&steps_job("Rename", JobTier::OnDemand))
        .expect("enqueues");

    wait_for(&runner, "the first steps", |_| {
        steps.load(Ordering::SeqCst) >= 3
    });
    let paused = runner.pause(job.id).expect("pauses");
    assert!(paused.paused);
    thread::sleep(Duration::from_millis(40));
    let held = steps.load(Ordering::SeqCst);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(
        steps.load(Ordering::SeqCst),
        held,
        "a paused job takes no steps"
    );
    assert!(held < 50);
    assert_eq!(job_status(&runner, job.id), Some(JobStatus::Running));

    let resumed = runner.resume(job.id).expect("resumes");
    assert!(!resumed.paused);
    wait_for(&runner, "completion", |runner| {
        job_status(runner, job.id) == Some(JobStatus::Completed)
    });
    assert_eq!(
        steps.load(Ordering::SeqCst),
        50,
        "it carried on where it stopped"
    );
}

#[test]
fn a_paused_queued_job_is_skipped_and_cancel_still_works_while_paused() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let steps = Arc::new(AtomicUsize::new(0));
    let held = {
        let mut raw = db.lock().expect("lock");
        let held = raw
            .enqueue_job(&steps_job("Held", JobTier::OnDemand))
            .expect("enqueues");
        raw.set_job_paused(held.id, true).expect("pauses");
        held
    };
    let runner = steps_runner(&db, &steps);
    let next = runner
        .enqueue(&steps_job("Next", JobTier::OnDemand))
        .expect("enqueues");
    let background = runner
        .enqueue(&steps_job("Background", JobTier::BackgroundCpu))
        .expect("enqueues");

    wait_for(&runner, "the later jobs", |runner| {
        job_status(runner, next.id) == Some(JobStatus::Completed)
            && job_status(runner, background.id) == Some(JobStatus::Completed)
    });
    assert_eq!(job_status(&runner, held.id), Some(JobStatus::Queued));

    runner.cancel(held.id).expect("cancels");
    assert_eq!(job_status(&runner, held.id), Some(JobStatus::Cancelled));

    let running = runner
        .enqueue(&steps_job("Running", JobTier::OnDemand))
        .expect("enqueues");
    wait_for(&runner, "the job to start", |runner| {
        job_status(runner, running.id) == Some(JobStatus::Running)
    });
    runner.pause(running.id).expect("pauses");
    runner.cancel(running.id).expect("cancels");
    wait_for(&runner, "the paused job to cancel", |runner| {
        job_status(runner, running.id) == Some(JobStatus::Cancelled)
    });
    assert!(matches!(
        runner.pause(running.id),
        Err(JobError::NotPausable { .. })
    ));
}

#[test]
fn a_paused_job_stays_paused_after_a_restart() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let job = {
        let mut raw = db.lock().expect("lock");
        let job = raw
            .enqueue_job(&steps_job("Left paused", JobTier::OnDemand))
            .expect("enqueues");
        raw.claim_next_job(true).expect("claims");
        raw.set_job_paused(job.id, true).expect("pauses");
        job
    };
    let steps = Arc::new(AtomicUsize::new(0));
    let runner = steps_runner(&db, &steps);
    thread::sleep(Duration::from_millis(100));
    let snap = runner.snapshot().expect("snapshot reads");
    let restored = snap
        .active
        .iter()
        .find(|active| active.id == job.id)
        .expect("still active");
    assert_eq!(restored.status, JobStatus::Queued);
    assert!(restored.paused);
    assert_eq!(steps.load(Ordering::SeqCst), 0);

    runner.resume(job.id).expect("resumes");
    wait_for(&runner, "completion", |runner| {
        job_status(runner, job.id) == Some(JobStatus::Completed)
    });
}

#[test]
fn one_job_holds_the_gpu_at_a_time() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let holders = Arc::new(AtomicUsize::new(0));
    let most_holders = Arc::new(AtomicUsize::new(0));
    let background_holds = Arc::new(Barrier::new(2));
    let (holders_worker, most_worker, holds_worker) = (
        Arc::clone(&holders),
        Arc::clone(&most_holders),
        Arc::clone(&background_holds),
    );

    let runner = JobRunner::start(Arc::clone(&db), move |exec| {
        let Ok(_gpu) = exec.gpu_permit() else {
            return JobOutcome::Interrupted;
        };
        let now = holders_worker.fetch_add(1, Ordering::SeqCst) + 1;
        most_worker.fetch_max(now, Ordering::SeqCst);
        if exec.job().tier == JobTier::Heavy {
            holds_worker.wait();
        }
        thread::sleep(Duration::from_millis(150));
        holders_worker.fetch_sub(1, Ordering::SeqCst);
        JobOutcome::Completed {
            done_items: 1,
            total_items: Some(1),
        }
    })
    .expect("runner starts");

    let heavy = runner
        .enqueue(&steps_job("Beat grids", JobTier::Heavy))
        .expect("enqueues");
    background_holds.wait();
    let on_demand = runner
        .enqueue(&steps_job("Analyse this track", JobTier::OnDemand))
        .expect("enqueues");
    wait_for(&runner, "both jobs", |runner| {
        job_status(runner, heavy.id) == Some(JobStatus::Completed)
            && job_status(runner, on_demand.id) == Some(JobStatus::Completed)
    });
    assert_eq!(most_holders.load(Ordering::SeqCst), 1);
}

#[test]
fn a_panicking_handler_fails_its_job_and_the_lane_runs_the_next() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let runner = JobRunner::start(Arc::clone(&db), |exec| {
        if exec.job().kind == "panics" {
            panic!("slice index out of range");
        }
        JobOutcome::Completed {
            done_items: 1,
            total_items: Some(1),
        }
    })
    .expect("runner starts");

    let panicking = runner
        .enqueue(&NewJob {
            kind: "panics".to_owned(),
            tier: JobTier::BackgroundCpu,
            label: "Analyse 1 track".to_owned(),
            payload_json: "{}".to_owned(),
            total_items: Some(1),
        })
        .expect("first job enqueues");
    wait_for(&runner, "the panicking job failing", |runner| {
        job_status(runner, panicking.id) == Some(JobStatus::Failed)
    });

    let next = runner
        .enqueue(&steps_job("Analyse 2 tracks", JobTier::BackgroundCpu))
        .expect("second job enqueues");
    wait_for(&runner, "the next job on the lane finishing", |runner| {
        job_status(runner, next.id) == Some(JobStatus::Completed)
    });

    let snap = runner.snapshot().expect("snapshot reads");
    let failed = snap
        .recent
        .iter()
        .find(|job| job.id == panicking.id)
        .expect("failed job is listed");
    assert_eq!(
        failed.error_message.as_deref(),
        Some("Analyse 1 track stopped with an internal error")
    );
}

#[test]
fn a_job_queued_as_its_lane_goes_idle_still_runs() {
    // Queuing the next job the moment the last one finishes lands while the lane is between
    // finding the queue empty and going to sleep, which is where a wake used to be lost. More
    // runners than cores make it likely that some lane is preempted inside that window.
    let runners = thread::available_parallelism().map_or(4, |n| n.get() * 2);
    let workers: Vec<_> = (0..runners)
        .map(|_| thread::spawn(queue_and_finish_jobs_back_to_back))
        .collect();
    for worker in workers {
        worker.join().expect("every queued job finished");
    }
}

fn queue_and_finish_jobs_back_to_back() {
    let db = Arc::new(Mutex::new(Database::open_in_memory().expect("db opens")));
    let runner = JobRunner::start(Arc::clone(&db), |_| JobOutcome::Completed {
        done_items: 1,
        total_items: Some(1),
    })
    .expect("runner starts");
    for round in 0..2_000 {
        let job = runner
            .enqueue(&steps_job(&format!("round {round}"), JobTier::OnDemand))
            .expect("enqueues");
        let started = std::time::Instant::now();
        loop {
            let status = db
                .lock()
                .expect("database lock")
                .job_by_id(job.id)
                .expect("job reads")
                .map(|job| job.status);
            if status == Some(JobStatus::Completed) {
                break;
            }
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "round {round} stayed {status:?}"
            );
            thread::yield_now();
        }
    }
}
