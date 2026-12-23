//! The review's PDF before and after (AG24, 2.8's `HunkReview` compare): the project as it is and a copy with
//! the changes laid over it, each compiled in a folder of its own with no shell escape, their pages side by side.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, Context, Image, ImageFormat, IntoElement, ObjectFit, ParentElement, Styled,
    StyledImage as _, Task, div, img, prelude::*, px,
};
use spectrum_ai::CancellationToken;
use spectrum_ai::agent::{Side, ToolContext, review_pdf};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};

use spectrum_ui::i18n::agents::Key as T;
use spectrum_ui::{IconName, icon, tr};

use super::hunks;
use super::panel::AgentPanel;
use super::tray::{ChangeKind, TrayChange};
use super::view::{Tone, button};

/// Pages drawn of each side, at most.
const PAGES: u32 = 12;
/// Their resolution: enough for a column of the panel.
const PPI: u32 = 90;

pub(super) enum Pages {
    Compiling,
    Shown(Vec<Arc<Image>>),
    Failed(String),
}

pub(super) struct Compare {
    pub before: Pages,
    pub after: Pages,
    /// The changes or the files are no longer what was compiled.
    pub stale: bool,
    cancel: CancellationToken,
    _tasks: Vec<Task<()>>,
}

impl Drop for Compare {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Compiles one side and draws its first pages; why not, when it fails.
async fn side(
    toolchain: spectrum_ai::agent::SharedToolchain,
    root: std::path::PathBuf,
    changes: Vec<(String, Option<String>)>,
    which: Side,
    context: ToolContext,
    cancel: CancellationToken,
    failed: String,
) -> Result<Vec<Vec<u8>>, String> {
    let state = std::env::temp_dir()
        .join("spectrum-review")
        .join(spectrum_ai::workspace::unique_id());
    let built = review_pdf(&toolchain, &root, changes, which, &state, &context, &cancel).await;
    let Some(pdf) = built.pdf else {
        let _ = std::fs::remove_dir_all(&state);
        let error = built.answer["error"].as_str().map(str::to_owned);
        let errors = spectrum_ai::agent::build_errors(&built.answer);
        return Err(error.or_else(|| errors.first().cloned()).unwrap_or(failed));
    };
    let mut pages = Vec::new();
    for page in 1..=PAGES {
        match super::host::page_png(pdf.clone(), page, PPI).await {
            Ok(png) => pages.push(png),
            Err(_) => break,
        }
    }
    let _ = std::fs::remove_dir_all(&state);
    Ok(pages)
}

/// What is laid over the project's files for each side: before, what is typed and not saved yet; after, the
/// same and each change as Apply would write it, the user's own edits since kept.
#[allow(clippy::type_complexity, reason = "two lists of files and their text")]
fn sides(
    tray: &[TrayChange],
    unsaved: Vec<(String, String)>,
    open: &HashMap<String, String>,
) -> [Vec<(String, Option<String>)>; 2] {
    let before: Vec<_> = unsaved.into_iter().map(|(p, t)| (p, Some(t))).collect();
    let mut after = before.clone();
    for change in tray {
        let mut change = change.clone();
        if let Some(text) = open.get(&change.path) {
            change.current = Some(text.clone());
        }
        let text = (change.kind != ChangeKind::Deleted).then(|| hunks::target(&change.review()));
        after.push((change.path, text));
    }
    [before, after]
}

impl AgentPanel {
    /// PDF before and after: compiles both sides, or closes them again.
    pub(super) fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.compare.take().is_some() {
            cx.notify();
        } else {
            self.compile_compare(cx);
        }
    }

    fn compile_compare(&mut self, cx: &mut Context<Self>) {
        let Some(toolchain) = self.toolchain.clone() else {
            self.compare = Some(Compare {
                before: Pages::Failed(tr(cx, T::NoCompilersYet).into()),
                after: Pages::Failed(tr(cx, T::NoCompilersYet).into()),
                stale: false,
                cancel: CancellationToken::new(),
                _tasks: Vec::new(),
            });
            cx.notify();
            return;
        };
        let ctx = (self.context)(cx);
        let changes = sides(&self.tray, ctx.unsaved_texts(cx), &ctx.open_texts(cx));
        let context = ToolContext {
            main_file: ctx.main_file,
            engine: ctx.engine,
            ..ToolContext::default()
        };
        let cancel = CancellationToken::new();
        let tasks = [Side::Before, Side::After]
            .into_iter()
            .zip(changes)
            .map(|(which, changes)| {
                let job = side(
                    toolchain.clone(),
                    self.root.clone(),
                    changes,
                    which,
                    context.clone(),
                    cancel.clone(),
                    tr(cx, T::DidNotCompile).to_owned(),
                );
                let done = crate::runtime::spawn_tokio(job);
                cx.spawn(async move |this, cx| {
                    let pages = match done.await {
                        Ok(Ok(pngs)) => Pages::Shown(
                            pngs.into_iter()
                                .map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png)))
                                .collect(),
                        ),
                        Ok(Err(why)) => Pages::Failed(why),
                        Err(e) => Pages::Failed(e.to_string()),
                    };
                    let _ = this.update(cx, |this, cx| {
                        if let Some(c) = &mut this.compare {
                            match which {
                                Side::Before => c.before = pages,
                                Side::After => c.after = pages,
                            }
                            cx.notify();
                        }
                    });
                })
            })
            .collect();
        self.compare = Some(Compare {
            before: Pages::Compiling,
            after: Pages::Compiling,
            stale: false,
            cancel,
            _tasks: tasks,
        });
        cx.notify();
    }

    /// The two columns, in the review's place.
    pub(super) fn compare_view(
        &self,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let compare = self.compare.as_ref()?;
        let column =
            |label: &'static str, pages: &Pages, busy: &'static str, failed: &'static str| {
                let body: AnyElement = match pages {
                    Pages::Compiling => div()
                        .text_size(px(11.5))
                        .text_color(theme.text_tertiary)
                        .child(busy)
                        .into_any_element(),
                    Pages::Failed(why) => div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .text_size(px(11.5))
                        .child(div().text_color(theme.text).child(failed))
                        .child(div().text_color(theme.text_tertiary).child(why.clone()))
                        .into_any_element(),
                    Pages::Shown(images) => div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .children(images.iter().map(|image| {
                            img(image.clone())
                                .w_full()
                                .object_fit(ObjectFit::Contain)
                                .rounded(px(4.))
                                .border_1()
                                .border_color(theme.border)
                        }))
                        .into_any_element(),
                };
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.text_secondary)
                            .child(label),
                    )
                    .child(body)
            };
        let stale = compare.stale.then(|| {
            div()
                .pb(px(8.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .text_size(px(11.5))
                .text_color(theme.text_secondary)
                .child(icon(IconName::TriangleAlert, 12., theme.amber))
                .child(div().child(tr(cx, T::CompareStale)))
                .child(
                    button(
                        "agent-compare-again",
                        tr(cx, T::CompileAgain),
                        Tone::Plain,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.compile_compare(cx))),
                )
        });
        Some(
            div()
                .id("agent-compare")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(10.))
                .children(stale)
                .child(
                    div()
                        .p(px(8.))
                        .rounded(px(RADIUS_CARD))
                        .border_1()
                        .border_color(theme.border)
                        .flex()
                        .gap(px(10.))
                        .child(column(
                            tr(cx, T::Before),
                            &compare.before,
                            tr(cx, T::CompilingAsIs),
                            tr(cx, T::AsIsFailed),
                        ))
                        .child(column(
                            tr(cx, T::After),
                            &compare.after,
                            tr(cx, T::CompilingWithChanges),
                            tr(cx, T::WithChangesFailed),
                        )),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// panels-25
    #[test]
    fn the_sides_are_the_open_text_and_what_apply_would_write() {
        let change = |path: &str, kind, original: &str, proposed: &str| TrayChange {
            path: path.into(),
            kind,
            original: original.into(),
            proposed: proposed.into(),
            current: Some(original.into()),
        };
        let tray = [
            change("a.tex", ChangeKind::Modified, "1\n2\n3\n", "1\n2\nTHREE\n"),
            change("old.tex", ChangeKind::Deleted, "x\n", ""),
        ];
        let mine = "mine\n2\n3\n".to_owned();
        let open = HashMap::from([("a.tex".to_owned(), mine.clone())]);
        let [before, after] = sides(&tray, vec![("a.tex".into(), mine.clone())], &open);
        assert_eq!(before, [("a.tex".to_owned(), Some(mine))]);
        // the later of two for one file is what is written
        assert_eq!(
            after[1..],
            [
                ("a.tex".to_owned(), Some("mine\n2\nTHREE\n".to_owned())),
                ("old.tex".to_owned(), None)
            ]
        );
    }
}
