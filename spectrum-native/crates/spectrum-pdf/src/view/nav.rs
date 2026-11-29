//! Getting round the PDF: pages by number and by key, the places bookmarks and links name, and
//! following a link that is clicked (contents, `\ref`, `\cite` jump; web links open the browser).

use super::{PdfPanel, PdfPanelEvent};
use crate::layout::{Layout, PAD};
use crate::nav::{LinkTarget, PdfLink, PdfTarget};
use gpui_kit::{Context, Pixels, Point, Window};
use spectrum_ui::input::InputState;

impl PdfPanel {
    /// Scrolls to a place in the PDF (now, or once it shows).
    pub fn go_to(&mut self, target: PdfTarget, cx: &mut Context<Self>) {
        self.target = Some(target);
        cx.notify();
    }

    /// Scrolls to the top of a page (0-based).
    pub fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.go_to(PdfTarget { page, y: None }, cx);
    }

    /// The next or previous page (a row of two in two-page view), the first or the last.
    pub(super) fn page_by(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some((page, count)) = self.page() else {
            return;
        };
        let step = if self.spread { 2 } else { 1 };
        let to = page.saturating_add_signed(by * step).min(count - 1);
        self.go_to_page(to, cx);
    }

    pub(super) fn page_to_end(&mut self, last: bool, cx: &mut Context<Self>) {
        if let Some((_, count)) = self.page() {
            self.go_to_page(if last { count - 1 } else { 0 }, cx);
        }
    }

    /// Puts the [`PdfTarget`] gone to in view: its spot a little below the top, as 2.8 did. It
    /// holds at every layout (the pane may still be settling its width) until the reader scrolls.
    pub(super) fn apply_target(&mut self, layout: &Layout) {
        let Some(target) = self.target else {
            return;
        };
        let Some(last) = layout.pages.len().checked_sub(1) else {
            return;
        };
        let b = layout.pages[target.page.min(last)];
        self.scroll.y = match target.y {
            Some(y) => b.y + y * layout.scale - PAD * 2.,
            None => b.y - PAD,
        };
    }

    /// The page box was typed in: Enter goes to the page, anything else puts it back.
    pub(super) fn page_typed(&mut self, go: bool, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self
            .page_input
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .ok();
        if let (true, Some(n), Some((_, count))) = (go, typed, self.page()) {
            self.go_to_page(n.clamp(1, count) - 1, cx);
            window.focus(&self.focus_handle, cx);
        }
        self.shown_page_text = None;
        cx.notify();
    }

    /// Keeps the page box showing the page in view while it isn't being typed in.
    pub(super) fn sync_page_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, count)) = self.page() else {
            return;
        };
        let text = (page + 1).to_string();
        let focused =
            gpui_kit::Focusable::focus_handle(self.page_input.read(cx), cx).is_focused(window);
        if !focused && self.shown_page_text.as_deref() != Some(text.as_str()) {
            self.page_input.update(cx, |input: &mut InputState, cx| {
                input.set_value(text.clone(), window, cx);
            });
            self.shown_page_text = Some(text);
        }
        if self.last_page != Some(page) {
            self.last_page = Some(page);
            cx.emit(PdfPanelEvent::PageChanged { page, count });
        }
    }

    /// Asks for the links of the pages in view that aren't read yet.
    pub(super) fn want_links(&mut self, pages: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let (Ok(engine), Some(doc)) = (&self.engine, &self.shown) else {
            return;
        };
        if self.links_doc != Some(doc.id) {
            self.links.clear();
            self.links_doc = Some(doc.id);
        }
        for page in pages {
            if self.links.contains_key(&page) {
                continue;
            }
            // an empty list until it's read, so it's asked once
            self.links.insert(page, Vec::new());
            let reading = engine.links(doc.id, page as u32);
            let id = doc.id;
            cx.spawn(async move |this, cx| {
                let found = reading.await.unwrap_or_default();
                let _ = this.update(cx, |panel, cx| {
                    if panel.links_doc == Some(id) {
                        panel.links.insert(page, found);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    /// The link under a window position.
    pub(super) fn link_at(&self, at: Point<Pixels>) -> Option<&PdfLink> {
        let (page, x, y) = self.point_on_page(at)?;
        self.links.get(&page)?.iter().find(|l| {
            let a = l.area;
            x >= a.x && x <= a.x + a.width && y >= a.y && y <= a.y + a.height
        })
    }

    pub(super) fn follow(&mut self, link: PdfLink, cx: &mut Context<Self>) {
        match link.target {
            LinkTarget::Page(target) => self.go_to(target, cx),
            LinkTarget::Web(url) => {
                // only what a browser or mail app should open, never a file or a script
                let lower = url.to_ascii_lowercase();
                if ["https://", "http://", "mailto:"]
                    .iter()
                    .any(|s| lower.starts_with(s))
                {
                    cx.open_url(&url);
                }
            }
            LinkTarget::Document => cx.emit(PdfPanelEvent::DocumentLink),
        }
    }
}
