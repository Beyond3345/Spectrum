//! Settings › Projects › Opening files (session 10a, 2.8's `FileDefaults`): on macOS a switch per kind
//! of file that makes Spectrum the default or gives the files back; on Windows, which keeps that choice
//! with the user, each kind says whether Spectrum opens it and how to choose it.

use super::SettingsView;
use super::catalogue::Field;
use crate::default_apps::{self, KINDS, capitalised, dotted};
use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, prelude::*,
};
use spectrum_core::UserNotice;
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{Tone, setting_row, status_chip, toggle};

/// What the system says opens each kind (in [`KINDS`] order; `None`: it couldn't tell), and whether
/// it is being asked or changed now.
#[derive(Default)]
pub(crate) struct OpeningState {
    kinds: Option<Vec<Option<bool>>>,
    busy: bool,
}

impl SettingsView {
    pub(super) fn opening_section(
        &mut self,
        field: &Field,
        found: bool,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.state.opening.kinds.is_none() && !self.state.opening.busy {
            self.read_opening(cx);
        }
        let help = if default_apps::SWITCHES {
            "Switch one on and Finder opens those files in Spectrum; off gives them back to the app that had them. Spectrum took LaTeX documents and bibliographies when it first opened. PDFs stay with your PDF viewer."
        } else {
            "Windows leaves the choice to you, for each kind of file. PDFs stay with your PDF viewer."
        };
        let busy = self.state.opening.busy;
        let mut list =
            div()
                .flex()
                .flex_col()
                .child(setting_row(theme, field.label, help, found, div()));
        for (ix, kind) in KINDS.iter().enumerate() {
            let on = self
                .state
                .opening
                .kinds
                .as_ref()
                .and_then(|o| o.get(ix).copied().flatten());
            let row = if default_apps::SWITCHES {
                let label = format!("Open {} with Spectrum", kind.name);
                let control = div()
                    .when(busy || on.is_none(), |d| d.opacity(0.45))
                    .child(toggle(
                        ("opening", ix),
                        on == Some(true),
                        label.clone(),
                        cx.listener(move |this, &open: &bool, window, cx| {
                            if !this.state.opening.busy {
                                this.switch_opening(ix, open, window, cx);
                            }
                        }),
                    ));
                setting_row(theme, label, dotted(kind.exts), found, control)
            } else {
                let (first, rest) = kind.exts.split_first().unwrap_or((&"", &[]));
                let also = if rest.is_empty() {
                    String::new()
                } else {
                    format!(", then do the same for {} files", dotted(rest))
                };
                let how = format!(
                    "Right-click a .{first} file, choose Open with › Choose another app, pick Spectrum and select Always{also}."
                );
                let state = match on {
                    Some(true) => status_chip(theme, true, "Spectrum opens these"),
                    Some(false) => status_chip(theme, false, "Another app"),
                    None => div().into_any_element(),
                };
                setting_row(theme, capitalised(kind.name), how, found, state)
            };
            list = list.child(row);
        }
        list.into_any_element()
    }

    /// Asks the system which app opens each kind, off the UI thread.
    pub(crate) fn read_opening(&mut self, cx: &mut Context<Self>) {
        self.state.opening.busy = true;
        let task = cx.background_executor().spawn(async move {
            KINDS
                .iter()
                .map(|k| default_apps::opens(k.exts))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let opening = task.await;
            let _ = this.update(cx, |this, cx| {
                this.state.opening.kinds = Some(opening);
                this.state.opening.busy = false;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn switch_opening(
        &mut self,
        ix: usize,
        open: bool,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(kind) = KINDS.get(ix).copied() else {
            return;
        };
        self.state.opening.busy = true;
        let dir = self.paths.data_dir.clone();
        let task = cx.background_executor().spawn(async move {
            if open {
                default_apps::claim(&dir, kind.exts)
            } else {
                default_apps::release(&dir, kind.exts)
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let (notice, tone) = match done {
                    Ok(()) if open => (
                        UserNotice::new(
                            format!("Spectrum now opens {} files", dotted(kind.exts)),
                            "",
                        ),
                        Tone::Success,
                    ),
                    Ok(()) => (
                        UserNotice::new(
                            format!(
                                "{} open in the app that had them before",
                                capitalised(kind.name)
                            ),
                            "",
                        ),
                        Tone::Success,
                    ),
                    Err(err) if open => (
                        UserNotice::new("Couldn’t make Spectrum the default", err),
                        Tone::Error,
                    ),
                    Err(err) => (
                        UserNotice::new("Couldn’t give the files back", err),
                        Tone::Error,
                    ),
                };
                Self::say(window, cx, &notice, tone);
                this.read_opening(cx);
            });
        })
        .detach();
        cx.notify();
    }
}
