//! Small choices saved in the background after the screen already shows them: one that couldn't be saved is
//! said, since it is back to the old one next time.

use gpui_kit::App;
use spectrum_core::notices::Key as N;
use spectrum_core::{UserNotice, notice_text};
use spectrum_ui::{Tone, show_notice};

/// "Couldn't save", and why.
pub(crate) fn couldnt_save(why: impl Into<String>) -> UserNotice {
    UserNotice::new(notice_text(N::CouldntSave), why)
}

/// Shows an error in the window being used, for work that has none of its own.
pub(crate) fn say(notice: &UserNotice, cx: &mut App) {
    let window = cx
        .active_window()
        .or_else(|| cx.windows().into_iter().next());
    if let Some(window) = window {
        let _ = window.update(cx, |_, window, cx| {
            show_notice(window, cx, notice, Tone::Error);
        });
    }
}

/// Runs `save` in the background; an error is logged and shown.
pub(crate) fn save_or_say<T: Send + 'static>(
    cx: &App,
    save: impl FnOnce() -> Result<T, UserNotice> + Send + 'static,
) {
    let saved = cx.background_executor().spawn(async move { save() });
    cx.spawn(async move |cx| {
        if let Err(notice) = saved.await {
            tracing::warn!(title = %notice.title, detail = %notice.detail, "a choice wasn't saved");
            cx.update(|cx| say(&notice, cx));
        }
    })
    .detach();
}
