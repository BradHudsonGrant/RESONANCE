//! How many tracks an analysis job works on at once. It takes what the machine has spare, and
//! gives it back as soon as another program needs it.

/// Threads each worker's beat model runs on. The rest of a track's analysis runs on the
/// worker's own thread.
pub const MODEL_THREADS: usize = 2;

/// Cores' worth of CPU left free, so the app itself and the rest of the desktop stay quick.
const KEPT_FREE_CORES: f32 = 1.0;

/// The memory one worker can hold at its peak: a long track decoded, its spectrum and the beat
/// model's working space.
pub const WORKER_MEMORY: u64 = 1_200 * 1024 * 1024;

/// Memory left free for everything else.
const KEPT_FREE_MEMORY: u64 = 2 * 1024 * 1024 * 1024;

/// What the machine is doing, measured while a job runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineLoad {
    pub logical_cores: usize,
    /// Cores' worth of CPU that other programs are using.
    pub others_busy: f32,
    /// Cores' worth of CPU this app is using, the workers included.
    pub own_busy: f32,
    /// Memory free for new work, in bytes.
    pub available_memory: u64,
}

/// The most workers a machine with `logical_cores` ever runs.
pub fn most_workers(logical_cores: usize) -> usize {
    logical_cores.saturating_sub(1).max(1)
}

/// How many workers should run, given that `current` are running and the machine is at
/// `load`. More are added one at a time, since a new worker's load only shows at the next
/// measurement, and only while the running ones are busy: a paused job uses no CPU, and
/// should not wake up to every worker at once. When other programs need the CPU or memory, the
/// count drops at once. One worker always runs, so a busy machine still gets its tracks analysed.
pub fn analysis_workers(current: usize, load: MachineLoad) -> usize {
    let current = current.max(1);
    // What a worker costs here, measured, since it depends on the processor and the tracks.
    let per_worker = if load.own_busy > 0.0 {
        (load.own_busy / current as f32).clamp(1.0, MODEL_THREADS as f32 + 1.0)
    } else {
        MODEL_THREADS as f32
    };
    let spare = (load.logical_cores as f32 - load.others_busy - KEPT_FREE_CORES).max(0.0);
    let by_cpu = (spare / per_worker).floor() as usize;
    // The memory the running workers hold now comes back to them when they take a new track.
    let usable =
        (load.available_memory + current as u64 * WORKER_MEMORY).saturating_sub(KEPT_FREE_MEMORY);
    let by_memory = usize::try_from(usable / WORKER_MEMORY).unwrap_or(usize::MAX);
    let room = by_cpu
        .min(by_memory)
        .min(most_workers(load.logical_cores))
        .max(1);
    let busy = load.own_busy >= current as f32 * 0.5;
    if room > current && busy {
        current + 1
    } else {
        room.min(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    fn load(others_busy: f32, own_busy: f32) -> MachineLoad {
        MachineLoad {
            logical_cores: 16,
            others_busy,
            own_busy,
            available_memory: 20 * GB,
        }
    }

    #[test]
    fn an_idle_machine_gets_one_more_worker_at_each_measurement() {
        let mut workers = 1;
        let mut steps = Vec::new();
        for _ in 0..12 {
            workers = analysis_workers(workers, load(0.3, workers as f32 * 1.5));
            steps.push(workers);
        }
        assert_eq!(steps[..4], [2, 3, 4, 5]);
        // 16 cores less one kept free and 0.3 used by others, at 1.5 cores a worker.
        assert_eq!(*steps.last().expect("steps"), 9);
    }

    #[test]
    fn workers_drop_at_once_when_another_program_wants_the_cpu() {
        assert_eq!(analysis_workers(9, load(10.0, 13.5)), 3);
        assert_eq!(analysis_workers(9, load(16.0, 13.5)), 1);
    }

    #[test]
    fn a_worker_is_never_counted_below_one_core_or_above_its_threads() {
        // 4 workers using 2.4 cores count as 1 core each.
        assert_eq!(analysis_workers(4, load(0.0, 2.4)), 5);
        assert_eq!(analysis_workers(15, load(0.0, 9.0)), 15);
        // Workers busier than their threads allow count as their threads and one more.
        assert_eq!(analysis_workers(7, load(0.0, 100.0)), 5);
    }

    #[test]
    fn idle_workers_get_no_company() {
        // Paused, or waiting on a slow disk: nothing is added, and nothing is taken away.
        assert_eq!(analysis_workers(1, load(0.0, 0.0)), 1);
        assert_eq!(analysis_workers(6, load(0.0, 0.5)), 6);
        // Another program's load still takes workers away.
        assert_eq!(analysis_workers(6, load(14.0, 0.5)), 1);
    }

    #[test]
    fn memory_limits_the_workers_too() {
        let short = MachineLoad {
            available_memory: GB,
            ..load(0.0, 3.0)
        };
        // 1 GB free and 2 workers' worth held, less 2 GB kept free.
        assert_eq!(analysis_workers(2, short), 1);
        let none = MachineLoad {
            available_memory: 0,
            ..load(0.0, 1.5)
        };
        assert_eq!(analysis_workers(1, none), 1);
    }

    #[test]
    fn a_small_machine_still_runs_one() {
        let small = MachineLoad {
            logical_cores: 2,
            ..load(0.0, 0.0)
        };
        assert_eq!(most_workers(2), 1);
        assert_eq!(analysis_workers(1, small), 1);
        assert_eq!(most_workers(1), 1);
    }
}
