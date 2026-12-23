//! Quitting (Cmd+Q, the app menu, the window's close button): every changed open file is written
//! first, on this thread, and the window's size and place kept. A file that can't be written stops
//! the quit and says "Changes weren't saved", with the work still open. The Dock's Quit and logging
//! out can't be stopped, so they write what they can ([`flush_all`] from `on_app_quit`).

use std::path::PathBuf;

use gpui_kit::base::Root;
use gpui_kit::{App, PromptLevel};

use crate::shell::ShellView;

/// Writes every changed editor in every Spectrum window now (the main window's and the Diagram
/// Composer's, which keeps a refused save beside the file) and keeps the main window's place; returns
/// the files that couldn't be written, with why.
pub fn flush_all(cx: &mut App) -> Vec<(PathBuf, String)> {
    let mut failed = Vec::new();
    for handle in cx.windows() {
        // every window's root is the kit's Root around the view (`gpui_kit::open_window`)
        let _ = handle.update(cx, |root, window, cx| {
            let Ok(root) = root.downcast::<Root>() else {
                return;
            };
            let view = root.read(cx).view().clone();
            if let Ok(shell) = view.clone().downcast::<ShellView>() {
                shell.update(cx, |shell, cx| {
                    shell.keep_window_state(window, cx);
                    failed.extend(shell.flush(window, cx));
                });
            } else if let Ok(composer) = view.downcast::<spectrum_diagram::ComposerView>() {
                composer.update(cx, |composer, cx| {
                    failed.extend(composer.flush());
                    cx.notify();
                });
            }
        });
    }
    failed
}

/// Runs `f` on the workspace of every main window that has a project open.
pub fn each_workspace(
    cx: &mut App,
    mut f: impl FnMut(
        &mut crate::workspace::WorkspaceView,
        &mut gpui_kit::Window,
        &mut gpui_kit::Context<crate::workspace::WorkspaceView>,
    ),
) {
    for handle in cx.windows() {
        let _ = handle.update(cx, |root, window, cx| {
            let Some(workspace) = root
                .downcast::<Root>()
                .ok()
                .and_then(|root| root.read(cx).view().clone().downcast::<ShellView>().ok())
                .and_then(|shell| shell.read(cx).workspace())
            else {
                return;
            };
            workspace.update(cx, |workspace, cx| f(workspace, window, cx));
        });
    }
}

/// What the dialog says about `failed`; `before` is the closing line's template (quitting,
/// updating or leaving the project).
pub fn failure_text(
    failed: &[(PathBuf, String)],
    before: spectrum_i18n::shell::Key,
    locale: spectrum_i18n::Locale,
) -> String {
    use spectrum_i18n::Message as _;
    use spectrum_i18n::shell::Key as K;
    let files: Vec<String> = failed
        .iter()
        .map(|(rel, why)| K::FailedFile.fill(locale, &[("name", &rel.display()), ("reason", why)]))
        .collect();
    before.fill(locale, &[("files", &files.join("\n"))])
}

/// The "Changes weren't saved" dialog over `window`.
pub fn not_saved_dialog(detail: &str, window: &mut gpui_kit::Window, cx: &mut App) {
    use spectrum_i18n::shell::Key as K;
    let _answer = window.prompt(
        PromptLevel::Critical,
        spectrum_ui::tr(cx, K::ChangesNotSaved),
        Some(detail),
        &[spectrum_ui::tr(cx, K::Ok)],
        cx,
    );
}

/// Quits once everything is written; otherwise says what wasn't and stays open. Call it deferred
/// (`cx.defer(quit)`), never from inside a window's update.
pub fn quit(cx: &mut App) {
    let failed = flush_all(cx);
    if failed.is_empty() {
        cx.quit();
        return;
    }
    tracing::error!(?failed, "quit stopped: changes weren't saved");
    let detail = failure_text(
        &failed,
        spectrum_i18n::shell::Key::StillOpenQuitting,
        spectrum_ui::locale(cx),
    );
    let window = cx
        .active_window()
        .or_else(|| cx.windows().into_iter().next());
    if let Some(window) = window {
        let _ = window.update(cx, |_, window, cx| not_saved_dialog(&detail, window, cx));
    }
}

/// The Dock's Quit, logging out, `cx.quit()`: write what can be written and end the compiles. Nothing can stop it now.
pub fn on_app_quit(cx: &mut App) -> impl Future<Output = ()> + use<> {
    let failed = flush_all(cx);
    if !failed.is_empty() {
        tracing::error!(?failed, "quitting: changes weren't saved");
    }
    spectrum_compile::stop_typst_watch(None);
    spectrum_compile::stop_preamble_formats();
    let runners = crate::workspace::close_all(cx);
    // GPUI gives it a moment, enough to end the engines and take their temporary folders away
    async move {
        for runner in runners {
            runner.idle().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_names_each_file() {
        let text = failure_text(
            &[(PathBuf::from("chapters/intro.tex"), "disk full".into())],
            spectrum_i18n::shell::Key::StillOpenQuitting,
            spectrum_i18n::Locale::EnAu,
        );
        assert!(text.starts_with("“chapters/intro.tex”: disk full\n\nYour work is still open."));
    }
}
