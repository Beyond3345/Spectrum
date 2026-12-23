//! Blueprint 14B's Update sheet: the versions and the verified mark, What's new, the download card
//! (progress, then ready), and Skip, Release page and the step's button. Drawn by the shell over any
//! screen while it is open.

use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use spectrum_core::update::Version;
use spectrum_core::update::manifest::Release;
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme, ToolbarSlot, editor_font_family};
use spectrum_ui::{IconName, PillButton, icon};

use super::{Stage, current, open_release_page};
use crate::tags::{Look, badge, tag};
use spectrum_i18n::shell::Key as K;
use spectrum_ui::{tr, tr_fill};

const WIDTH: f32 = 560.;

/// `44123456` → `42.1 MB` (binary megabytes, as Finder and Explorer count a download).
pub(crate) fn megabytes(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)] // a download's size, shown to one decimal
    let mb = bytes as f64 / 1_048_576.;
    format!("{mb:.1} MB")
}

/// The card's progress line: `29.4 / 42.1 MB (70%)`.
pub(crate) fn progress_text(done: u64, total: u64) -> String {
    let pc = done.saturating_mul(100) / total.max(1);
    let total_mb = megabytes(total);
    let done_mb = megabytes(done);
    format!("{} / {total_mb} ({pc}%)", done_mb.trim_end_matches(" MB"))
}

/// The sheet, while it's open.
pub fn sheet(theme: &SpectrumTheme, cx: &App) -> Option<AnyElement> {
    let (version, release, stage) = super::sheet_state(cx)?;
    let body = div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .px(px(20.))
                .child(header(
                    theme,
                    &version,
                    release.is_some().then(|| mark(&stage)),
                    cx,
                ))
                .child(notes(theme, &version, release.as_ref(), cx))
                .child(card(theme, release.as_ref(), &stage, cx)),
        )
        .child(actions(theme, &version, &stage, cx));
    Some(
        spectrum_ui::sheet(
            "update-sheet",
            theme,
            WIDTH,
            tr(cx, K::UpdateSpectrum),
            |_, cx| super::close_sheet(cx),
            body,
        )
        .into_any_element(),
    )
}

/// What is known of a release whose signed manifest was read: the file itself is checked once it is here.
pub(crate) fn mark(stage: &Stage) -> K {
    match stage {
        Stage::Restart(_) => K::VerifiedBadge,
        _ => K::SignedBadge,
    }
}

fn header(theme: &SpectrumTheme, version: &Version, mark: Option<K>, cx: &App) -> impl IntoElement {
    let sage = theme.toolbar(ToolbarSlot::Diagram);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .px(px(7.))
                .py(px(2.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .font_family(editor_font_family())
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_secondary)
                .child(format!("{} → {version}", current())),
        )
        .children(mark.map(|mark| badge(tr(cx, mark), sage)))
}

fn notes(
    theme: &SpectrumTheme,
    version: &Version,
    release: Option<&Release>,
    cx: &App,
) -> impl IntoElement {
    let lines: Vec<String> = release.map(|r| r.notes.clone()).unwrap_or_default();
    let list = if lines.is_empty() {
        div()
            .text_size(px(12.))
            .text_color(theme.text_secondary)
            .child(tr(cx, K::ReleasePageListsNew))
            .into_any_element()
    } else {
        div()
            .id("update-notes")
            .max_h(px(132.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(lines.into_iter().map(|line| {
                div()
                    .flex()
                    .gap(px(7.))
                    .text_size(px(12.))
                    .text_color(theme.text_secondary)
                    .child(div().flex_none().child("•"))
                    .child(div().flex_1().min_w_0().child(line))
            }))
            .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.text_tertiary)
                .child(tr_fill(cx, K::WhatsNewIn, &[("version", version)])),
        )
        .child(list)
}

/// The download card: what's happening, the figures, the bar and the note under it.
fn card(
    theme: &SpectrumTheme,
    release: Option<&Release>,
    stage: &Stage,
    cx: &App,
) -> impl IntoElement {
    let size = release.map(|r| megabytes(r.asset.size)).unwrap_or_default();
    let safe = tr(cx, K::SavedBeforeRestart);
    let (title, figure, fill, note, problem): (K, String, Option<f32>, String, bool) = match stage {
        Stage::Checking => (
            K::CheckingRelease,
            String::new(),
            None,
            String::new(),
            false,
        ),
        Stage::Ready => (
            K::ReadyToDownload,
            size,
            Some(0.),
            tr(cx, K::VerifiedBySpectrum).into(),
            false,
        ),
        #[allow(clippy::cast_precision_loss)] // a fraction for the bar
        Stage::Downloading { done, total } => (
            K::DownloadingUpdate,
            progress_text(*done, *total),
            Some(*done as f32 / (*total).max(1) as f32),
            safe.into(),
            false,
        ),
        Stage::Restart(_) => (K::ReadyToInstall, size, Some(1.), safe.into(), false),
        Stage::Failed(why) => (K::UpdateDidntFinish, size, None, why.clone(), true),
        Stage::Ineligible(why) => (K::CantUpdateInPlace, String::new(), None, why.clone(), true),
        Stage::PageOnly(why) => (K::InstallFromPage, String::new(), None, why.clone(), true),
    };
    let bar = fill.map(|fill| {
        div()
            .h(px(6.))
            .w_full()
            .rounded_full()
            .bg(theme.border)
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(gpui_kit::relative(fill.clamp(0., 1.)))
                    .rounded_full()
                    .bg(theme.accent_muted),
            )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(10.))
        .py(px(9.))
        .rounded(px(RADIUS_CONTROL))
        .bg(theme.bg_subtle)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .children(problem.then(|| icon(IconName::CircleAlert, 14., theme.red)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.text)
                        .child(tr(cx, title)),
                )
                .child(
                    div()
                        .flex_none()
                        .font_family(editor_font_family())
                        .text_color(theme.text_secondary)
                        .child(figure),
                ),
        )
        .children(bar)
        .children((!note.is_empty()).then(|| {
            div()
                .text_size(px(11.))
                .text_color(if problem {
                    theme.text_secondary
                } else {
                    theme.text_tertiary
                })
                .child(note)
        }))
}

fn actions(theme: &SpectrumTheme, version: &Version, stage: &Stage, cx: &App) -> impl IntoElement {
    let page = version.clone();
    let page_only = matches!(stage, Stage::PageOnly(_) | Stage::Ineligible(_));
    let main: AnyElement = match stage {
        Stage::Checking => PillButton::primary("update-go", tr(cx, K::DownloadAndUpdate))
            .disabled(true)
            .into_any_element(),
        Stage::Ready => PillButton::primary("update-go", tr(cx, K::DownloadAndUpdate))
            .on_click(|_, _, cx| super::download_and_update(cx))
            .into_any_element(),
        Stage::Failed(_) => PillButton::primary("update-go", tr(cx, K::TryAgain))
            .on_click(|_, _, cx| super::download_and_update(cx))
            .into_any_element(),
        Stage::Downloading { .. } => div()
            .flex()
            .gap(px(8.))
            .child(
                PillButton::secondary("update-cancel", tr(cx, spectrum_i18n::ui::Key::Cancel))
                    .on_click(|_, _, cx| super::cancel_download(cx)),
            )
            .child(PillButton::primary("update-go", tr(cx, K::RestartToUpdate)).disabled(true))
            .into_any_element(),
        Stage::Restart(_) => PillButton::primary("update-go", tr(cx, K::RestartToUpdate))
            .on_click(|_, _, cx| cx.defer(super::restart_to_update))
            .into_any_element(),
        Stage::PageOnly(_) | Stage::Ineligible(_) => {
            let page = page.clone();
            PillButton::primary("update-go", tr(cx, K::ReleasePage))
                .on_click(move |_, _, cx| open_release_page(&page, cx))
                .into_any_element()
        }
    };
    div()
        .flex_none()
        .px(px(20.))
        .pt(px(14.))
        .pb(px(16.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            tag(
                "update-skip",
                tr_fill(cx, K::SkipVersion, &[("version", version)]),
                Look::Plain,
                theme,
            )
            .on_click(|_, _, cx| super::skip(cx)),
        )
        .children((!page_only).then(|| {
            tag("update-page", tr(cx, K::ReleasePage), Look::Plain, theme)
                .on_click(move |_, _, cx| open_release_page(&page, cx))
        }))
        .child(div().flex_1())
        .child(main)
}

#[cfg(test)]
mod tests {
    /// visual-19: nothing is called verified before the file is here.
    #[test]
    fn a_release_is_verified_once_downloaded() {
        use super::{K, Stage, mark};
        assert_eq!(mark(&Stage::Ready), K::SignedBadge);
        let half = Stage::Downloading { done: 1, total: 2 };
        assert_eq!(mark(&half), K::SignedBadge);
        let here = Stage::Restart(super::super::Handoff::Setup("s.exe".into()));
        assert_eq!(mark(&here), K::VerifiedBadge);
    }

    #[test]
    fn sizes_read_as_the_plan_shows_them() {
        assert_eq!(super::megabytes(44_123_456), "42.1 MB");
        assert_eq!(
            super::progress_text(30_828_134, 44_144_435),
            "29.4 / 42.1 MB (69%)"
        );
        assert_eq!(super::progress_text(0, 0), "0.0 / 0.0 MB (0%)");
    }
}
