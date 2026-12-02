// the `_task` is held to keep the wait running; assigning another cancels it
#![allow(clippy::used_underscore_binding)]

//! The maths at the cursor in a small popover under it (2.8's `mathPreview.ts`), and Preview
//! this figure (`⌥⌘P`, `⇧⌥P` on Windows, where Ctrl-Alt is `AltGr`). The editor finds what to show
//! and asks for it with [`PreviewEvent`]; whoever renders (KaTeX-like maths, a standalone
//! compile) answers with [`EditorView::set_maths_image`] or [`EditorView::set_maths_note`].

use std::time::Duration;

use gpui::{
    AnyElement, Context, EventEmitter, ImageSource, IntoElement, ObjectFit, SharedString, Task,
    div, img, prelude::*, px,
};
use spectrum_theme::{RADIUS_CARD, SpectrumTheme};

use super::{EditorView, TypingSettings};
use crate::{FigurePiece, Language, MathsSpan, figure_at, maths_at, paragraph_start};

/// How long the cursor rests before the maths under it is asked for.
pub const MATHS_PREVIEW_DELAY: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewEvent {
    /// Render this maths (it is what the popover now waits for).
    Maths(MathsSpan),
    /// The cursor left the maths: the popover is gone.
    MathsHidden,
    /// Compile this piece of the file alone with the document's preamble.
    Figure(FigurePiece),
}

impl EventEmitter<PreviewEvent> for EditorView {}

#[derive(Clone)]
enum Shown {
    Waiting,
    Image(ImageSource),
    /// "No preview: …", never a guess at the picture.
    Note(SharedString),
}

#[derive(Default)]
pub(crate) struct MathsPreview {
    span: Option<MathsSpan>,
    shown: Option<Shown>,
    /// Escape hid the maths that starts here, until the cursor leaves it.
    hidden: Option<usize>,
    _task: Option<Task<()>>,
}

impl EditorView {
    /// Looks for the maths at the cursor once it has rested; called on every cursor move or edit.
    pub(crate) fn schedule_maths_preview(&mut self, cx: &mut Context<Self>) {
        let wanted = TypingSettings::get(cx).maths_preview
            && matches!(
                self.document.read(cx).language(),
                Some(Language::Latex | Language::Markdown)
            );
        if !wanted {
            self.hide_maths(cx);
            return;
        }
        let rest = cx.background_executor().timer(MATHS_PREVIEW_DELAY);
        self.maths._task = Some(cx.spawn(async move |this, cx| {
            rest.await;
            let _ = this.update(cx, Self::find_maths);
        }));
    }

    fn find_maths(&mut self, cx: &mut Context<Self>) {
        let document = self.document.read(cx);
        let head = self.selections.primary().head;
        let text = document.buffer().text();
        let start = if document.language() == Some(Language::Markdown) {
            paragraph_start(&text, head)
        } else {
            0
        };
        let span = maths_at(&text, head, start);
        if self.maths.hidden.is_some() && span.as_ref().map(|s| s.range.start) != self.maths.hidden
        {
            self.maths.hidden = None;
        }
        let span = span.filter(|_| self.maths.hidden.is_none());
        if span == self.maths.span {
            return;
        }
        let same_maths = matches!((&span, &self.maths.span), (Some(a), Some(b)) if a.tex == b.tex && a.display == b.display);
        if let Some(span) = span.clone() {
            if !same_maths {
                self.maths.shown = Some(Shown::Waiting);
                cx.emit(PreviewEvent::Maths(span));
            }
        } else {
            self.maths.shown = None;
            cx.emit(PreviewEvent::MathsHidden);
        }
        self.maths.span = span;
        cx.notify();
    }

    fn hide_maths(&mut self, cx: &mut Context<Self>) {
        self.maths._task = None;
        if self.maths.span.take().is_some() {
            self.maths.shown = None;
            cx.emit(PreviewEvent::MathsHidden);
            cx.notify();
        }
    }

    /// Escape: hides the popover until the cursor leaves that maths. `false` when none shows.
    pub(crate) fn dismiss_maths(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(span) = &self.maths.span else {
            return false;
        };
        self.maths.hidden = Some(span.range.start);
        self.hide_maths(cx);
        true
    }

    /// The maths waiting for a picture: the one `PreviewEvent::Maths` last asked for.
    pub fn maths_preview(&self) -> Option<&MathsSpan> {
        self.maths.span.as_ref()
    }

    /// The rendering of `tex`, if it is still the maths at the cursor.
    pub fn set_maths_image(
        &mut self,
        tex: &str,
        image: impl Into<ImageSource>,
        cx: &mut Context<Self>,
    ) {
        if self.maths.span.as_ref().is_some_and(|s| s.tex == tex) {
            self.maths.shown = Some(Shown::Image(image.into()));
            cx.notify();
        }
    }

    /// Why `tex` can't be shown ("No preview: \qty isn't known"), if it is still at the cursor.
    pub fn set_maths_note(
        &mut self,
        tex: &str,
        note: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if self.maths.span.as_ref().is_some_and(|s| s.tex == tex) {
            self.maths.shown = Some(Shown::Note(note.into()));
            cx.notify();
        }
    }

    /// Preview this figure: asks for the picture, table, float or display maths at the cursor
    /// (or the selection) to be compiled alone. `false` when the cursor is in none.
    pub fn preview_figure(&mut self, cx: &mut Context<Self>) -> bool {
        let document = self.document.read(cx);
        if document.language() != Some(Language::Latex) {
            return false;
        }
        let Some(piece) = figure_at(&document.buffer().text(), self.selections.primary().range())
        else {
            return false;
        };
        cx.emit(PreviewEvent::Figure(piece));
        true
    }

    /// The popover under the maths, placed in the editor's own coordinates.
    pub(crate) fn maths_popover(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let span = self.maths.span.as_ref()?;
        let shown = self.maths.shown.clone()?;
        let frame = self.frame.as_ref()?;
        let caret = self
            .caret_bounds(
                span.range.end.min(self.document.read(cx).buffer().len()),
                cx,
            )
            .or_else(|| self.caret_bounds(self.selections.primary().head, cx))?;
        let theme = cx.global::<SpectrumTheme>();
        let width = frame.bounds.size.width;
        let left = (caret.left() - frame.bounds.left())
            .min(width - px(240.))
            .max(px(8.));
        let height = frame.bounds.size.height;
        let top = caret.bottom() - frame.bounds.top() + px(6.);
        // too little room under the maths: above the cursor's line instead, as 2.8's tooltip flipped
        let above = (height - top < px(120.))
            .then(|| self.caret_bounds(self.selections.primary().head, cx))
            .flatten()
            .map(|head| head.top() - frame.bounds.top() - px(6.));
        let room = above.unwrap_or(height - top - px(8.)).max(px(40.));
        let body = match shown {
            Shown::Waiting => div()
                .text_size(px(12.))
                .text_color(theme.text_tertiary)
                .child(spectrum_ui::tr(
                    cx,
                    spectrum_ui::i18n::editor::Key::Rendering,
                ))
                .into_any_element(),
            Shown::Note(note) => div()
                .text_size(px(12.))
                .text_color(theme.text_secondary)
                .child(note)
                .into_any_element(),
            // a wide equation scales down inside the card, never past its rounded edge
            Shown::Image(source) => img(source)
                .max_w_full()
                .max_h((room - px(18.)).min(px(280.)))
                .object_fit(ObjectFit::ScaleDown)
                .into_any_element(),
        };
        let card = div().absolute().left(left);
        let card = match above {
            Some(bottom_of) => card.bottom(height - bottom_of),
            None => card.top(top),
        };
        Some(
            card.max_w((width - left - px(8.)).min(px(584.)))
                .max_h(room)
                .overflow_hidden()
                .px(px(12.))
                .py(px(8.))
                .bg(theme.bg_panel)
                .border_1()
                .border_color(theme.border)
                .rounded(px(RADIUS_CARD))
                .shadow_md()
                .child(body)
                .into_any_element(),
        )
    }
}
