//! Measures how busy the machine is, so analysis can take what is spare.

use resonance_core::analysis_pace::MachineLoad;
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System,
};

/// CPU and memory use since the last reading. The first reading after `new` covers the time
/// since then, so leave at least `sysinfo::MINIMUM_CPU_UPDATE_INTERVAL` between them.
pub(crate) struct LoadGauge {
    system: System,
    own: Pid,
}

impl LoadGauge {
    /// None where the platform can't say, and analysis then runs one track at a time.
    pub(crate) fn new() -> Option<Self> {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_usage())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let own = sysinfo::get_current_pid().ok()?;
        let mut gauge = Self {
            system: System::new_with_specifics(refresh).ok()?,
            own,
        };
        gauge.refresh();
        (!gauge.system.cpus().is_empty()).then_some(gauge)
    }

    fn refresh(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[self.own]),
            false,
            ProcessRefreshKind::nothing().with_cpu(),
        );
    }

    pub(crate) fn read(&mut self) -> MachineLoad {
        self.refresh();
        let logical_cores = self.system.cpus().len();
        let all_busy = self.system.global_cpu_usage() / 100.0 * logical_cores as f32;
        // A process's figure is per core, so a process using 3 whole cores reads 300.
        let own_busy = self
            .system
            .process(self.own)
            .map_or(0.0, |process| process.cpu_usage() / 100.0);
        MachineLoad {
            logical_cores,
            others_busy: (all_busy - own_busy).max(0.0),
            own_busy,
            available_memory: self.system.available_memory(),
        }
    }
}
