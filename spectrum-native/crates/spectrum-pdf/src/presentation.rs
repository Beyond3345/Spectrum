//! Presentation mode (2.8's `PdfPresentation`), for slides: a full-screen window of its own with one
//! page at a time as large as the screen allows. →, ↓, Space, Page Down, Enter and a click go on;
//! ←, ↑, Page Up and Backspace go back; Home and End go to the first and last page; Escape ends it,
//! leaving the PDF pane at the page reached. The page before stays until the next is drawn.

use crate::colour::PageColour;
use crate::engine::{PdfDoc, PdfEngine, PixelRect, RenderRequest, page_pixels};
use crate::view::{Image, PdfPanel, to_image};
use gpui_kit::{
    App, AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, Styled, Task, WeakEntity, Window, WindowBounds,
    WindowOptions, canvas, div, img, px,
};
use std::path::PathBuf;

/// Where a key moves the slides: by a page, or to the first or last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    By(isize),
    First,
    Last,
    End,
}

fn key_move(key: &str) -> Option<Move> {
    Some(match key {
        "right" | "down" | "pagedown" | "space" | "enter" => Move::By(1),
        "left" | "up" | "pageup" | "backspace" => Move::By(-1),
        "home" => Move::First,
        "end" => Move::Last,
        "escape" => Move::End,
        _ => return None,
    })
}

/// The page a move lands on, kept inside the PDF.
fn moved(page: usize, count: usize, by: Move) -> usize {
    let last = count.saturating_sub(1);
    match by {
        Move::By(n) => page.saturating_add_signed(n).min(last),
        Move::First => 0,
        Move::Last => last,
        Move::End => page.min(last),
    }
}

pub struct PresentationView {
    focus: FocusHandle,
    engine: Option<PdfEngine>,
    doc: Option<PdfDoc>,
    page: usize,
    colour: PageColour,
    /// The page drawn, its image and the window size it was drawn for.
    shown: Option<(usize, Image, (u32, u32))>,
    drawing: Option<(usize, (u32, u32))>,
    size: Bounds<gpui_kit::Pixels>,
    panel: WeakEntity<PdfPanel>,
    _tasks: Vec<Task<()>>,
    render_task: Option<Task<()>>,
}

/// Opens presentation mode on `path` at `page` (0-based) in a full-screen window.
pub(crate) fn present(
    path: PathBuf,
    page: usize,
    colour: PageColour,
    panel: WeakEntity<PdfPanel>,
    cx: &mut App,
) {
    let bounds = cx.primary_display().map_or_else(
        || Bounds::centered(None, gpui_kit::size(px(1280.), px(800.)), cx),
        |d| d.bounds(),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Fullscreen(bounds)),
        titlebar: None,
        focus: true,
        show: true,
        ..WindowOptions::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        cx.new(|cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let engine = PdfEngine::shared().ok();
            let mut tasks = Vec::new();
            if let Some(engine) = &engine {
                let opening = engine.open(path);
                tasks.push(cx.spawn(async move |this, cx| {
                    if let Ok(doc) = opening.await {
                        let _ = this.update(cx, |view: &mut PresentationView, cx| {
                            view.page = view.page.min(doc.pages.len().saturating_sub(1));
                            view.doc = Some(doc);
                            cx.notify();
                        });
                    }
                }));
            }
            PresentationView {
                focus,
                engine,
                doc: None,
                page,
                colour,
                shown: None,
                drawing: None,
                size: Bounds::default(),
                panel,
                _tasks: tasks,
                render_task: None,
            }
        })
    });
    cx.spawn(async move |_| {
        if let Err(err) = opened.await {
            tracing::warn!(%err, "presentation mode couldn't open its window");
        }
    })
    .detach();
}

impl PresentationView {
    fn go(&mut self, by: Move, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.doc.as_ref().map_or(1, |d| d.pages.len());
        self.page = moved(self.page, count, by);
        if by == Move::End {
            let page = self.page;
            let _ = self.panel.update(cx, |p, cx| p.go_to_page(page, cx));
            if let (Some(engine), Some(doc)) = (&self.engine, &self.doc) {
                engine.close(doc.id);
            }
            window.remove_window();
            return;
        }
        cx.notify();
    }

    /// Asks for the page at the window's size when it isn't drawn or drawing.
    fn want(&mut self, scale_factor: f32, cx: &mut Context<Self>) {
        let (Some(engine), Some(doc)) = (&self.engine, &self.doc) else {
            return;
        };
        let (w, h) = (
            f32::from(self.size.size.width),
            f32::from(self.size.size.height),
        );
        if w < 1. || h < 1. {
            return;
        }
        let size = doc.pages[self.page];
        let scale = (w / size.width).min(h / size.height) * scale_factor;
        let pixels = page_pixels(size, scale);
        let want = (self.page, pixels);
        if self
            .shown
            .as_ref()
            .is_some_and(|(p, _, s)| (*p, *s) == want)
            || self.drawing == Some(want)
        {
            return;
        }
        self.drawing = Some(want);
        let rendering = engine.render(RenderRequest {
            doc: doc.id,
            page: self.page as u32,
            scale,
            colour: self.colour,
            rects: vec![PixelRect {
                x: 0,
                y: 0,
                width: pixels.0,
                height: pixels.1,
            }],
        });
        self.render_task = Some(cx.spawn(async move |this, cx| {
            let bitmap = rendering.await.ok().and_then(|mut b| b.pop());
            let _ = this.update(cx, |view, cx| {
                if let Some(image) = bitmap.and_then(to_image)
                    && let Some((_, old, _)) = view.shown.replace((want.0, image, want.1))
                {
                    cx.drop_image(old, None);
                }
                view.drawing = None;
                cx.notify();
            });
        }));
    }
}

impl Render for PresentationView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.want(window.scale_factor(), cx);
        let weak = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, _, cx| {
                let _ = weak.update(cx, |view, cx| {
                    if view.size.size != bounds.size {
                        view.size = bounds;
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let count = self.doc.as_ref().map_or(0, |d| d.pages.len());
        let scale = window.scale_factor();
        let page = self.shown.as_ref().map(|(_, image, (w, h))| {
            img(image.clone())
                .w(px(*w as f32 / scale))
                .h(px(*h as f32 / scale))
        });
        div()
            .track_focus(&self.focus)
            .size_full()
            .relative()
            // the stage is black whatever the theme, as a projector wants
            .bg(gpui_kit::black())
            .flex()
            .items_center()
            .justify_center()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if let Some(by) = key_move(&e.keystroke.key) {
                    this.go(by, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.go(Move::By(1), window, cx)),
            )
            .child(measure)
            .children(page)
            .when(count > 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(16.))
                        .right(px(20.))
                        .text_size(px(13.))
                        .text_color(gpui_kit::hsla(0., 0., 0.6, 1.))
                        .child(format!("{} / {count}", self.page + 1)),
                )
            })
    }
}

use gpui_kit::prelude::FluentBuilder as _;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_through_the_slides_and_stop_at_the_ends() {
        assert_eq!(key_move("space"), Some(Move::By(1)));
        assert_eq!(key_move("pageup"), Some(Move::By(-1)));
        assert_eq!(key_move("escape"), Some(Move::End));
        assert_eq!(key_move("a"), None);
        assert_eq!(moved(0, 5, Move::By(-1)), 0);
        assert_eq!(moved(4, 5, Move::By(1)), 4);
        assert_eq!(moved(2, 5, Move::Last), 4);
        assert_eq!(moved(2, 5, Move::First), 0);
        assert_eq!(moved(9, 5, Move::End), 4);
    }
}
