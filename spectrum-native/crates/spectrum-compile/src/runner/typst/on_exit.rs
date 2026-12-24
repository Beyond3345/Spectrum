//! Kept Typst ends with the program that started it. The watchers live in a static list, which is never dropped,
//! so a program that ends without calling [`super::stop_typst_watch`] (a test, say) would otherwise leave its
//! `typst watch` running. The app's own quit stops them first; this catches the rest.
//!
//! - Unix: a C `atexit` hook stops every watcher when the program exits normally.
//! - Windows: each watcher joins one job that kills what is in it once its handle closes, which Windows does
//!   however the program ends, a crash or a forced quit included.
#![allow(unsafe_code)]

/// Ties a watcher that has just started to this program's life.
pub(super) fn tie(child: &tokio::process::Child) {
    #[cfg(unix)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let _ = child;
        ONCE.call_once(|| {
            extern "C" fn stop() {
                // ignored: a panic can't unwind out of an exit hook
                let _ = std::panic::catch_unwind(super::watch::stop_at_exit);
            }
            // SAFETY: `stop` is a C-ABI function that takes nothing and never unwinds.
            if unsafe { libc::atexit(stop) } != 0 {
                tracing::warn!("couldn't register the exit hook that stops kept Typst");
            }
        });
    }
    #[cfg(windows)]
    windows::join(child);
}

#[cfg(windows)]
mod windows {
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
    use std::ptr::null;
    use std::sync::OnceLock;

    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    /// Open until the program ends: the static is never dropped, and the handle isn't inherited.
    static JOB: OnceLock<Option<OwnedHandle>> = OnceLock::new();

    fn create() -> Option<OwnedHandle> {
        // SAFETY: default security (so not inherited), no name
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: a handle CreateJobObjectW has just returned, owned only here
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).ok()?;
        // SAFETY: the structure this information class takes, with its size
        let set = unsafe {
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            )
        };
        (set != 0).then_some(job)
    }

    pub(super) fn join(child: &tokio::process::Child) {
        let (Some(job), Some(process)) = (JOB.get_or_init(create), child.raw_handle()) else {
            tracing::warn!("kept Typst isn't tied to Spectrum: no job for it");
            return;
        };
        // SAFETY: two open handles (the child's is held by `child`)
        if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
            tracing::warn!("kept Typst isn't tied to Spectrum: it couldn't join the job");
        }
    }
}
