//! Document insights in the PDF's place (session 11d): the toolbar's Insights button and the
//! palette show or hide the panel; it is read again on opening, on Refresh, after each compile and
//! a moment after edits while it shows. A click on a row goes to its line.

use super::{Jump, WorkspaceView};
use crate::actions::ToggleInsights;
use crate::insights::{InsightsEvent, InsightsPanel, Request, TypstWords};
use gpui_kit::{AppContext, Context, Entity, Subscription, Task, Window};
use std::path::Path;
use std::time::Duration;

/// 2.8 read the source again 300 ms after an edit; the scan parses every file, so a little longer.
const EDIT_PAUSE: Duration = Duration::from_millis(600);

/// The panel, made when first shown.
pub(super) struct Insights {
    panel: Entity<InsightsPanel>,
    open: bool,
    _subscription: Subscription,
    pending: Task<()>,
}

impl WorkspaceView {
    pub fn insights_open(&self) -> bool {
        self.insights.as_ref().is_some_and(|i| i.open)
    }

    pub fn insights(&self) -> Option<&Entity<InsightsPanel>> {
        self.insights.as_ref().map(|i| &i.panel)
    }

    /// Shows the panel in the PDF's place (the PDF pane comes back if hidden), or the PDF again.
    pub fn set_insights_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.insights.is_none() {
            if !open {
                return;
            }
            let (root, cache) = (self.root.clone(), self.cache_dir.clone());
            let panel = cx.new(|cx| InsightsPanel::new(root, cache, cx));
            let subscription =
                cx.subscribe_in(&panel, window, |this, _, event, window, cx| match event {
                    InsightsEvent::Jump { file, line } => {
                        this.jump_to(file, Jump::Line(*line), window, cx);
                    }
                    InsightsEvent::Refresh => this.refresh_insights(cx),
                    InsightsEvent::OpenTodo(link) => this.open_todo_link(None, link, window, cx),
                });
            self.insights = Some(Insights {
                panel,
                open: false,
                _subscription: subscription,
                pending: Task::ready(()),
            });
        }
        if open && self.grammar_open() {
            self.set_grammar_open(false, window, cx);
        }
        if let Some(insights) = &mut self.insights {
            insights.open = open;
        }
        if open {
            self.show_pdf_pane(cx);
            self.refresh_insights(cx);
            self.feed_insights(cx);
        }
        cx.notify();
    }

    pub(super) fn on_toggle_insights(
        &mut self,
        _: &ToggleInsights,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_insights_open(!self.insights_open(), window, cx);
    }

    /// Reads the document again, with the open files' unsaved text.
    pub(super) fn refresh_insights(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self
            .insights
            .as_ref()
            .filter(|i| i.open)
            .map(|i| i.panel.clone())
        else {
            return;
        };
        let Some(doc) = self.compile_target() else {
            panel.update(cx, InsightsPanel::clear);
            return;
        };
        let files = self
            .items
            .iter()
            .filter(|i| !i.is_dir())
            .map(|i| i.rel.clone())
            .collect();
        let open = self
            .docs
            .iter()
            .map(|d| (d.rel.clone(), d.document.read(cx).buffer().text()))
            .collect();
        let dirty = self
            .docs
            .iter()
            .any(|d| d.document.read(cx).document().is_dirty());
        let typst_version = Some(self.options.typst_version.clone()).filter(|v| !v.is_empty());
        let tools = super::toolchain(cx);
        let task = cx.spawn(async move |_, cx| {
            let tools = tools.await;
            panel.update(cx, |panel, cx| {
                panel.refresh(
                    Request {
                        doc,
                        files,
                        open,
                        dirty,
                        tools,
                        typst_version,
                    },
                    cx,
                );
            });
        });
        if let Some(insights) = &mut self.insights {
            insights.pending = task;
        }
    }

    /// An edit: read again once typing pauses, while the panel shows.
    pub(super) fn insights_edited(&mut self, cx: &mut Context<Self>) {
        let Some(insights) = self.insights.as_mut().filter(|i| i.open) else {
            return;
        };
        insights.pending = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(EDIT_PAUSE).await;
            let _ = this.update(cx, Self::refresh_insights);
        });
    }

    /// Tinymist's word count of the PDF it compiled.
    pub(super) fn typst_words(
        &mut self,
        path: &str,
        words: usize,
        chars: usize,
        cjk_chars: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = self.insights.as_ref().map(|i| i.panel.clone()) else {
            return;
        };
        let path = Path::new(path.strip_prefix("file://").unwrap_or(path));
        let doc = [Some(self.root.as_path()), self.real_root.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|root| path.strip_prefix(root).ok())
            .map_or_else(|| path.to_path_buf(), Path::to_path_buf);
        panel.update(cx, |panel, cx| {
            panel.set_typst_words(
                Some(TypstWords {
                    doc,
                    words,
                    chars,
                    cjk_chars,
                }),
                cx,
            );
        });
    }
}
