//! The runner's libc calls: killing a compile's process group, and the hook that does it when this program exits.
#![allow(unsafe_code)]

use std::collections::BTreeSet;
use std::sync::{Mutex, Once, PoisonError};

/// The leaders of the groups running now.
pub(super) static RUNNING: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

/// Has the group killed when this program exits, unless it [`ended`] first: its time limit lives in this program, so
/// a document that loops would run on for ever. A crash doesn't call it.
pub(super) fn kill_at_exit(pid: u32) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        extern "C" fn stop() {
            // ignored: a panic can't unwind out of an exit hook
            let _ = std::panic::catch_unwind(|| {
                // only tried: a thread holding the lock can't hold up the exit
                if let Ok(running) = RUNNING.try_lock() {
                    running.iter().copied().for_each(kill_group);
                }
            });
        }
        // SAFETY: `stop` is a C-ABI function that takes nothing and never unwinds.
        if unsafe { libc::atexit(stop) } != 0 {
            tracing::warn!("couldn't register the exit hook that stops a compile's programs");
        }
    });
    RUNNING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(pid);
}

pub(super) fn ended(pid: u32) {
    RUNNING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&pid);
}

/// `killpg(pid, SIGKILL)`: the child was started as its group's leader (`process_group(0)`), so this stops it and
/// everything it started (latexmk's pdflatex, Biber's unpacked Perl). A group that is gone already is fine.
pub(crate) fn kill_group(pid: u32) {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return;
    };
    if pid <= 1 {
        return;
    }
    // SAFETY: killpg takes plain integers and touches no memory of ours; a stale group only gives ESRCH.
    unsafe {
        libc::killpg(pid, libc::SIGKILL);
    }
}
