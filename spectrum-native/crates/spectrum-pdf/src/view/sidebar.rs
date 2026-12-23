//! The PDF's sidebar, docked beside the pages (2.8's `PdfSidebar`). Contents lists the PDF's
//! bookmarks with the section being read marked; a PDF without any (no hyperref) lists the source's
//! headings the workspace gives it ([`PdfPanel::set_source_contents`]). Pages has a thumbnail of
//! each page, drawn while near the view, the page being read outlined. A click goes there.

use super::{Image, PdfPanel, PdfPanelEvent, drop_textures, to_image};
use crate::engine::{PixelRect, RenderRequest, page_pixels};
use crate::nav::OutlineEntry;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, img, prelude::*, px,
};
use spectrum_theme::SpectrumTheme;
use spectrum_ui::i18n::pdf::Key as T;
use spectrum_ui::{Segmented, SpectrumIcon, tr};

/// Which list the sidebar shows (kept with the project's layout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Contents,
    Pages,
    /// The shown PDF's sticky notes (session 11c).
    Notes,
}

/// The sidebar's width: 2.8's, or less in a narrow pane so the pages keep most of it.
pub(super) fn sidebar_width(pane: f32) -> f32 {
    (pane * 0.4).clamp(120., 188.)
}

/// The width from which the tabs' names fit with a count on Notes; below it they are icons.
const TAB_WORDS_FROM: f32 = 180.;

/// Thumbnails kept at once (each is a few hundred kB).
const KEPT_THUMBS: usize = 40;
/// The thumbnails' padding and the gap under each label.
const THUMB_PAD: f32 = 10.;
const LABEL: f32 = 18.;

impl PdfPanel {
    /// Whether the sidebar shows, and which tab it shows or last showed.
    pub fn sidebar(&self) -> (bool, SidebarTab) {
        (self.sidebar_open, self.sidebar_tab)
    }

    pub fn set_sidebar(&mut self, open: bool, tab: SidebarTab, cx: &mut Context<Self>) {
        if (open, tab) != (self.sidebar_open, self.sidebar_tab) {
            self.sidebar_open = open;
            self.sidebar_tab = tab;
            if !open {
                self.drop_thumbs(cx);
            }
            cx.emit(PdfPanelEvent::LayoutChanged);
            cx.notify();
        }
    }

    /// The source's headings, for a PDF without bookmarks; a click on one is
    /// [`PdfPanelEvent::SourceHeading`] with its index.
    pub fn set_source_contents(&mut self, headings: Vec<(String, usize)>, cx: &mut Context<Self>) {
        if headings != self.source_contents {
            self.source_contents = headings;
            cx.notify();
        }
    }

    /// The PDF's bookmarks, read when it shows.
    pub fn outline(&self) -> &[OutlineEntry] {
        &self.outline
    }

    pub(super) fn read_outline(&mut self, cx: &mut Context<Self>) {
        let (Ok(engine), Some(doc)) = (&self.engine, &self.shown) else {
            return;
        };
        let reading = engine.outline(doc.id);
        cx.spawn(async move |this, cx| {
            let outline = reading.await.unwrap_or_default();
            let _ = this.update(cx, |panel, cx| {
                panel.outline = outline;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn drop_thumbs(&mut self, cx: &mut Context<Self>) {
        self.thumb_jobs.clear();
        drop_textures(self.thumbs.drain().map(|(_, image)| image).collect(), cx);
    }

    /// The bookmark being read: the last one at or above the top of the view.
    fn section(&self) -> Option<usize> {
        let (page, _) = self.page()?;
        self.outline
            .iter()
            .rposition(|e| e.target.is_some_and(|t| t.page <= page))
    }

    pub(super) fn sidebar_panel(
        &mut self,
        width: f32,
        window: &mut Window,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tab = self.sidebar_tab;
        let weak = cx.entity().downgrade();
        let list = match tab {
            SidebarTab::Contents => self.contents(theme, cx),
            SidebarTab::Pages => self.thumbnails(width, window, theme, cx),
            SidebarTab::Notes => self.notes_list(width < TAB_WORDS_FROM, theme, cx),
        };
        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.bg_panel)
            .rounded_bl(px(spectrum_ui::PANEL_CORNER))
            .child(
                div().flex_none().p(px(6.)).flex().justify_center().child(
                    [
                        (T::Contents, SpectrumIcon::PdfOutline),
                        (T::Pages, SpectrumIcon::ViewGrid),
                        (T::Notes, SpectrumIcon::PdfNote),
                    ]
                    .into_iter()
                    .fold(
                        Segmented::new("pdf-sidebar-tabs").fill(),
                        |tabs, (name, glyph)| {
                            if width >= TAB_WORDS_FROM {
                                tabs.item(tr(cx, name))
                            } else {
                                tabs.icon_item(glyph, tr(cx, name))
                            }
                        },
                    )
                    .count(2, self.marks.notes.len())
                    .selected(match tab {
                        SidebarTab::Contents => 0,
                        SidebarTab::Pages => 1,
                        SidebarTab::Notes => 2,
                    })
                    .on_select(move |&ix, _, cx| {
                        let tab =
                            [SidebarTab::Contents, SidebarTab::Pages, SidebarTab::Notes][ix.min(2)];
                        let _ = weak.update(cx, |p, cx| p.set_sidebar(true, tab, cx));
                    }),
                ),
            )
            .child(list)
            .into_any_element()
    }

    fn contents(&self, theme: &SpectrumTheme, cx: &mut Context<Self>) -> AnyElement {
        let row = |id: usize, title: String, indent: usize, active: bool| {
            div()
                .id(("pdf-contents", id))
                .flex()
                .items_center()
                .gap(px(6.))
                .min_h(px(26.))
                .pl(px(8. + indent as f32 * 12.))
                .pr(px(8.))
                .py(px(3.))
                .rounded(px(8.))
                .text_size(px(12.))
                .text_color(if active {
                    theme.text
                } else {
                    theme.text_secondary
                })
                .when(active, |d| {
                    d.bg(theme.bg_selected).font_weight(FontWeight::MEDIUM)
                })
                .hover(|s| s.bg(theme.bg_hover))
                .cursor_pointer()
                .child(div().flex_1().min_w_0().truncate().child(title))
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        if self.outline.is_empty() {
            let base = self.source_contents.iter().map(|h| h.1).min().unwrap_or(0);
            for (ix, (title, level)) in self.source_contents.iter().enumerate() {
                rows.push(
                    row(ix, title.clone(), level - base, false)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(PdfPanelEvent::SourceHeading(ix));
                        }))
                        .into_any_element(),
                );
            }
            let hint = tr(
                cx,
                if self.source_contents.is_empty() {
                    T::NoHeadings
                } else {
                    T::FromSource
                },
            );
            rows.push(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .text_size(px(11.))
                    .text_color(theme.text_tertiary)
                    .child(hint)
                    .into_any_element(),
            );
        } else {
            let base = self.outline.iter().map(|e| e.level).min().unwrap_or(0);
            let section = self.section();
            for (ix, entry) in self.outline.iter().enumerate() {
                let target = entry.target;
                let page = target.map(|t| t.page + 1);
                rows.push(
                    row(
                        ix,
                        entry.title.clone(),
                        entry.level - base,
                        section == Some(ix),
                    )
                    .children(page.map(|p| {
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(theme.text_tertiary)
                            .child(p.to_string())
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(target) = target {
                            this.go_to(target, cx);
                        }
                    }))
                    .into_any_element(),
                );
            }
        }
        div()
            .id("pdf-contents-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(6.))
            .pb(px(8.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .children(rows)
            .into_any_element()
    }

    /// Each page's thumbnail box (top and height in the list) at the sidebar's width.
    fn thumb_boxes(&self, inner: f32) -> Vec<(f32, f32)> {
        let Some(doc) = &self.shown else {
            return Vec::new();
        };
        let mut y = THUMB_PAD;
        doc.pages
            .iter()
            .map(|p| {
                let h = inner * p.height / p.width;
                let b = (y, h);
                y += h + LABEL + THUMB_PAD;
                b
            })
            .collect()
    }

    fn thumbnails(
        &mut self,
        width: f32,
        window: &mut Window,
        theme: &SpectrumTheme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let inner = width - THUMB_PAD * 2.;
        let boxes = self.thumb_boxes(inner);
        let scroll = -f32::from(self.thumb_scroll.offset().y);
        let (_, height) = self.view_size();
        let near: Vec<usize> = boxes
            .iter()
            .enumerate()
            .filter(|(_, (y, h))| y + h > scroll - height && *y < scroll + height * 2.)
            .map(|(i, _)| i)
            .collect();
        self.want_thumbs(&near, inner * window.scale_factor(), cx);
        let current = self.page().map(|(p, _)| p);
        let paper = super::paper(self.colour);
        let rows = boxes.iter().enumerate().map(|(i, (_, h))| {
            let active = current == Some(i);
            div()
                .id(("pdf-thumb", i))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.go_to_page(i, cx)))
                .child(
                    div()
                        .w(px(inner))
                        .h(px(*h))
                        .rounded(px(3.))
                        .overflow_hidden()
                        .bg(paper)
                        .border_2()
                        .border_color(if active { theme.accent } else { theme.border })
                        .children(
                            self.thumbs
                                .get(&i)
                                .map(|image| img(image.clone()).size_full()),
                        ),
                )
                .child(
                    div()
                        .h(px(LABEL - 4.))
                        .text_size(px(11.))
                        .text_color(if active {
                            theme.text
                        } else {
                            theme.text_tertiary
                        })
                        .child((i + 1).to_string()),
                )
        });
        div()
            .id("pdf-thumbs")
            .track_scroll(&self.thumb_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(THUMB_PAD))
            .flex()
            .flex_col()
            .gap(px(THUMB_PAD))
            .children(rows)
            .into_any_element()
    }

    /// Draws the thumbnails of `pages` that aren't drawn or drawing, `pixels` wide.
    fn want_thumbs(&mut self, pages: &[usize], pixels: f32, cx: &mut Context<Self>) {
        let (Ok(engine), Some(doc)) = (self.engine.clone(), self.shown.clone()) else {
            return;
        };
        if self.thumbs_doc != Some((doc.id, self.colour, pixels as u32)) {
            self.drop_thumbs(cx);
            self.thumbs_doc = Some((doc.id, self.colour, pixels as u32));
        }
        // the far ones go first when too many are kept, never one that is wanted now: it would only be drawn again
        if self.thumbs.len() > KEPT_THUMBS {
            let middle = pages.first().copied().unwrap_or(0);
            let mut held: Vec<usize> = self.thumbs.keys().copied().collect();
            held.retain(|page| !pages.contains(page));
            held.sort_by_key(|p| std::cmp::Reverse(p.abs_diff(middle)));
            let evicted = held
                .into_iter()
                .take(self.thumbs.len() - KEPT_THUMBS)
                .filter_map(|page| self.thumbs.remove(&page))
                .collect();
            drop_textures(evicted, cx);
        }
        for &page in pages {
            if self.thumbs.contains_key(&page) || self.thumb_jobs.contains_key(&page) {
                continue;
            }
            let size = doc.pages[page];
            let scale = pixels / size.width;
            let (width, height) = page_pixels(size, scale);
            let rendering = engine.render(RenderRequest {
                doc: doc.id,
                page: page as u32,
                scale,
                colour: self.colour,
                rects: vec![PixelRect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                }],
            });
            let key = self.thumbs_doc;
            let task = cx.spawn(async move |this, cx| {
                let bitmap = rendering.await.ok().and_then(|mut b| b.pop());
                let _ = this.update(cx, |panel, cx| {
                    panel.thumb_jobs.remove(&page);
                    let image: Option<Image> = bitmap.and_then(to_image);
                    if let (Some(image), true) = (image, panel.thumbs_doc == key) {
                        if let Some(old) = panel.thumbs.insert(page, image) {
                            drop_textures(vec![old], cx);
                        }
                        cx.notify();
                    }
                });
            });
            self.thumb_jobs.insert(page, task);
        }
    }
}
