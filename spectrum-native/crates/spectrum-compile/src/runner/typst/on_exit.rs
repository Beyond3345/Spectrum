//! Stops every kept Typst when this program exits normally. The watchers live in a static list, which is never
//! dropped, so a program that exits without calling [`super::stop_typst_watch`] (a test, say) would otherwise
//! leave its `typst watch` running. The app's own quit stops them first; this catches the rest.
//! Windows has no hook yet.
#![allow(unsafe_code)]

/// Called before each watcher starts; registers the hook once.
pub(super) fn register() {
    #[cfg(unix)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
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
}
