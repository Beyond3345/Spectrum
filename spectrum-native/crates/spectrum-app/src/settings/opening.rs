//! Settings › Projects › Opening files (session 10a, 2.8's `FileDefaults`): on macOS a switch per kind
//! of file that makes Spectrum the default or gives the files back; on Windows, which keeps that choice
//! with the user, each kind says whether Spectrum opens it and how to choose it.

use super::SettingsView;
use super::catalogue::Field;
use crate::default_apps::{self, KINDS};
use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, prelude::*,
};
use spectrum_core::UserNotice;
use spectrum_i18n::settings::Key as S;
use spectrum_i18n::{Locale, Message as _};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::{Tone, setting_row, status_chip, toggle, tr, tr_fill};

/// Each kind's words, in [`KINDS`] order: its switch, its name, and the notice when Spectrum gives
/// its files back.
pub(crate) const KIND_WORDS: [(S, S, S); 5] = [
    (S::OpenLatexDocs, S::LatexDocs, S::LatexDocsBack),
    (S::OpenBibs, S::Bibs, S::BibsBack),
    (S::OpenOtherTex, S::OtherTex, S::OtherTexBack),
    (S::OpenTypstDocs, S::TypstDocs, S::TypstDocsBack),
    (S::OpenMarkdownDocs, S::MarkdownDocs, S::MarkdownDocsBack),
];

/// `.tex and .ltx`; `.sty, .cls and .clo`, in the UI's language.
pub(crate) fn dotted(exts: &[&str], locale: Locale) -> String {
    let names: Vec<String> = exts.iter().map(|e| format!(".{e}")).collect();
    and_list(&names, locale)
}

/// `a`; `a and b`; `a, b and c`, in the UI's language.
pub(crate) fn and_list(names: &[String], locale: Locale) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => S::ListAnd.fill(
            locale,
            &[
                ("rest", &rest.join(S::ListComma.text(locale))),
                ("last", last),
            ],
        ),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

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
        let help = tr(
            cx,
            if default_apps::SWITCHES {
                S::OpeningHelpMac
            } else {
                S::OpeningHelpWindows
            },
        );
        let busy = self.state.opening.busy;
        let mut list =
            div()
                .flex()
                .flex_col()
                .child(setting_row(theme, field.label, help, found, div()));
        for (ix, (kind, (switch, name, _))) in KINDS.iter().zip(KIND_WORDS).enumerate() {
            let on = self
                .state
                .opening
                .kinds
                .as_ref()
                .and_then(|o| o.get(ix).copied().flatten());
            let row = if default_apps::SWITCHES {
                let label = tr(cx, switch);
                let control = div()
                    .when(busy || on.is_none(), |d| d.opacity(0.45))
                    .child(toggle(
                        ("opening", ix),
                        on == Some(true),
                        label,
                        cx.listener(move |this, &open: &bool, window, cx| {
                            if !this.state.opening.busy {
                                this.switch_opening(ix, open, window, cx);
                            }
                        }),
                    ));
                setting_row(
                    theme,
                    label,
                    dotted(kind.exts, spectrum_ui::locale(cx)),
                    found,
                    control,
                )
            } else {
                let (first, rest) = kind.exts.split_first().unwrap_or((&"", &[]));
                let how = if rest.is_empty() {
                    tr_fill(cx, S::HowToOpen, &[("first", first)])
                } else {
                    tr_fill(
                        cx,
                        S::HowToOpenMore,
                        &[
                            ("first", first),
                            ("rest", &dotted(rest, spectrum_ui::locale(cx))),
                        ],
                    )
                };
                let state = match on {
                    Some(true) => status_chip(theme, true, tr(cx, S::SpectrumOpensThese)),
                    Some(false) => status_chip(theme, false, tr(cx, S::AnotherApp)),
                    None => div().into_any_element(),
                };
                setting_row(theme, tr(cx, name), how, found, state)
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
        let (Some(kind), Some((_, _, back))) =
            (KINDS.get(ix).copied(), KIND_WORDS.get(ix).copied())
        else {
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
                            tr_fill(
                                cx,
                                S::NowOpens,
                                &[("exts", &dotted(kind.exts, spectrum_ui::locale(cx)))],
                            ),
                            "",
                        ),
                        Tone::Success,
                    ),
                    Ok(()) => (UserNotice::new(tr(cx, back), ""), Tone::Success),
                    Err(err) if open => (UserNotice::new(tr(cx, S::CantTake), err), Tone::Error),
                    Err(err) => (UserNotice::new(tr(cx, S::CantGiveBack), err), Tone::Error),
                };
                Self::say(window, cx, &notice, tone);
                this.read_opening(cx);
            });
        })
        .detach();
        cx.notify();
    }
}
