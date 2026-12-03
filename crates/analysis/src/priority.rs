//! Analysis gives way to the rest of the app. Its threads run below normal priority and leave a
//! core free, so a command the user is waiting on never queues behind a model.

use std::num::NonZeroUsize;
use std::thread;

/// How many threads analysis may keep busy at once: every core but one, and never fewer than one.
pub fn worker_threads() -> usize {
    worker_threads_for(thread::available_parallelism().map_or(1, NonZeroUsize::get))
}

pub fn worker_threads_for(cores: usize) -> usize {
    cores.saturating_sub(1).max(1)
}

/// Puts the calling thread below normal priority. Returns false where the platform refused or
/// has no such call, and the thread carries on at the priority it had.
pub fn lower_current_thread() -> bool {
    platform::lower_current_thread()
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };

    #[expect(unsafe_code, reason = "a Win32 call with no safe wrapper in the tree")]
    pub fn lower_current_thread() -> bool {
        // SAFETY: GetCurrentThread returns a pseudo handle that is always valid for the caller
        // and needs no closing.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) != 0 }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod platform {
    /// Linux keeps a nice value per thread. 10 is what `nice` gives a command by default.
    const BACKGROUND_NICE: libc::c_int = 10;

    #[expect(unsafe_code, reason = "a libc call with no safe wrapper in the tree")]
    pub fn lower_current_thread() -> bool {
        // SAFETY: gettid has no preconditions, and setpriority only reads its arguments.
        unsafe {
            let Ok(thread) = libc::id_t::try_from(libc::gettid()) else {
                return false;
            };
            libc::setpriority(libc::PRIO_PROCESS, thread, BACKGROUND_NICE) == 0
        }
    }
}

#[cfg(target_vendor = "apple")]
mod platform {
    #[expect(unsafe_code, reason = "a libc call with no safe wrapper in the tree")]
    pub fn lower_current_thread() -> bool {
        // SAFETY: the call changes only the calling thread's quality-of-service class.
        unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0) == 0 }
    }
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple"
)))]
mod platform {
    pub fn lower_current_thread() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_core_is_left_free_and_at_least_one_thread_works() {
        assert_eq!(worker_threads_for(0), 1);
        assert_eq!(worker_threads_for(1), 1);
        assert_eq!(worker_threads_for(2), 1);
        assert_eq!(worker_threads_for(16), 15);
        assert!(worker_threads() >= 1);
    }

    #[test]
    fn a_thread_can_lower_itself() {
        let lowered = thread::spawn(lower_current_thread)
            .join()
            .expect("thread finishes");
        assert_eq!(
            lowered,
            cfg!(any(
                windows,
                target_os = "linux",
                target_os = "android",
                target_vendor = "apple"
            ))
        );
    }
}
