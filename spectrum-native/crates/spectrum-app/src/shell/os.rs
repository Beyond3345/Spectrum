//! The shell's side of the OS (session 10a): files handed over by Finder, Explorer or a second launch,
//! the window's size and place, and writing changed files before quitting or leaving a project.

use super::{Screen, ShellView};
use crate::window_state::{self, WindowState};
use gpui_kit::{Context, Task, Window};
use spectrum_core::project;
use spectrum_ui::{Tone, show_notice};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long the window rests before its new size and place are kept.
const KEEP_AFTER: Duration = Duration::from_millis(500);

impl ShellView {
    /// Opens what Finder, Explorer or a second launch handed over and brings the window forward: a
    /// folder as a project, a LaTeX, BibTeX, Typst or Markdown file with its project (the first of
    /// several; PDFs never).
    // ponytail: several files at once open the first, as 2.8 did
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        window.activate_window();
        cx.activate(true);
        let Some(path) = paths
            .into_iter()
            .find(|p| p.is_dir() || (project::openable(p) && p.is_file()))
        else {
            return;
        };
        if path.is_dir() {
            self.open_project(path, window, cx);
            return;
        }
        let registry = self.paths.registry_file();
        let refused = crate::home::refused_folders(&self.paths);
        let task = cx
            .background_executor()
            .spawn(async move { project::open_file(&registry, &path, &refused) });
        cx.spawn_in(window, async move |this, cx| {
            let opened = task.await;
            let _ = this.update_in(cx, |this, window, cx| match opened {
                Ok((root, rel)) => this.open_file_in(&root, &rel, window, cx),
                Err(err) => show_notice(window, cx, &err.notice(), Tone::Error),
            });
        })
        .detach();
    }

    /// Shows `rel` in the project at `root`, opening the project unless it is the one showing.
    fn open_file_in(
        &mut self,
        root: &Path,
        rel: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let showing = matches!(&self.screen, Screen::Workspace(w) if w.read(cx).root() == root);
        if !showing {
            self.open_project(root.to_path_buf(), window, cx);
        }
        if let Screen::Workspace(w) = &self.screen
            && w.read(cx).root() == root
        {
            w.update(cx, |w, cx| w.open(Path::new(rel), window, cx));
        }
    }

    /// Writes the open project's changed files now; the ones that couldn't be written, with why.
    /// Settings, when open, first takes the field being typed in and writes its changes; a skill's
    /// file with unsaved text counts as not saved.
    pub(crate) fn flush(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(PathBuf, String)> {
        let mut failed = match &self.screen {
            Screen::Workspace(w) => w.update(cx, crate::workspace::WorkspaceView::flush_now),
            _ => Vec::new(),
        };
        if let Some(settings) = self.settings() {
            if let Err(err) = settings.update(cx, |s, cx| s.flush_now(window, cx)) {
                failed.push((self.paths.settings_file(), err.to_string()));
            }
            // a skill's file has its own Save
            if let Some(file) = settings.read(cx).unsaved_skill_file(cx) {
                let why = spectrum_ui::tr(cx, spectrum_i18n::settings::Key::NotSaved);
                failed.push((file, why.to_owned()));
            }
        }
        failed
    }

    /// Before the project closes (Home, another project, the setup page): its changed files are
    /// written. False, with "Changes weren't saved" said, when one couldn't be: the project stays.
    pub(super) fn leave_project(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let failed = self.flush(window, cx);
        if failed.is_empty() {
            return true;
        }
        let detail = crate::quit::failure_text(
            &failed,
            spectrum_i18n::shell::Key::StillOpenLeaving,
            spectrum_ui::locale(cx),
        );
        crate::quit::not_saved_dialog(&detail, window, cx);
        false
    }

    /// Keeps the window's size and place now (quitting).
    pub(crate) fn keep_window_state(&self, window: &Window, cx: &gpui_kit::App) {
        window_state::save(&self.paths.data_dir, &state_of(window, cx));
    }

    /// The window moved or changed size: kept once it rests.
    pub(super) fn bounds_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = state_of(window, cx);
        let dir = self.paths.data_dir.clone();
        let rest = cx.background_executor().timer(KEEP_AFTER);
        self.keep_bounds = cx.background_executor().spawn(async move {
            rest.await;
            window_state::save(&dir, &state);
        });
    }
}

fn state_of(window: &Window, cx: &gpui_kit::App) -> WindowState {
    let display = window
        .display(cx)
        .and_then(|d| d.uuid().ok())
        .map(|uuid| uuid.to_string());
    WindowState::of(window.window_bounds(), display)
}

/// A finished task, for the shell's "nothing to keep yet".
pub(super) fn idle() -> Task<()> {
    Task::ready(())
}
