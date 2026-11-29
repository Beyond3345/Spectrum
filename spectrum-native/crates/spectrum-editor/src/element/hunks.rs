//! Suggested edits: the lines an edit replaces tinted red with a − in the gutter, its new lines in
//! green block rows with a + under them, then a row with Accept and Reject.

use gpui::{
    App, Bounds, Hsla, Pixels, SharedString, TextAlign, TextRun, Window, fill, point, px, size,
};
use spectrum_theme::SpectrumTheme;

use crate::Buffer;
use crate::view::{EditorView, Frame, FrameLine, HunkEvent, replaced_lines};

const PILL_PAD: Pixels = px(10.);
const PILL_GAP: Pixels = px(6.);

fn full_width(frame: &Frame, y: Pixels, rows: usize) -> Bounds<Pixels> {
    Bounds::new(
        point(frame.bounds.left(), frame.bounds.top() + y),
        size(frame.bounds.size.width, frame.look.line_height * rows),
    )
}

/// A one-character mark in the gutter's dot column.
fn gutter_mark(
    frame: &Frame,
    y: Pixels,
    mark: &'static str,
    colour: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let run = TextRun {
        len: mark.len(),
        font: frame.look.font.clone(),
        color: colour,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(
        SharedString::new_static(mark),
        frame.look.font_size,
        &[run],
        None,
    );
    let at = point(
        frame.bounds.left() + frame.gutter.dot_x - shaped.width / 2.,
        frame.bounds.top() + y,
    );
    let _ = shaped.paint(
        at,
        frame.look.line_height,
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

/// Under the text: the replaced lines' tint.
pub(super) fn paint_replaced(
    frame: &Frame,
    view: &EditorView,
    buffer: &Buffer,
    theme: &SpectrumTheme,
    window: &mut Window,
) {
    for block in view.hunk_blocks() {
        let lines = replaced_lines(block, buffer);
        for fl in frame.lines.iter().filter(|l| lines.contains(&l.line)) {
            let rows = fl.layout.rows.len();
            window.paint_quad(fill(full_width(frame, fl.y, rows), theme.red_soft));
        }
    }
}

/// The two buttons of each block on screen, in window coordinates.
pub(crate) fn buttons(frame: &Frame) -> Vec<(Bounds<Pixels>, HunkEvent)> {
    let mut out = Vec::new();
    for fl in &frame.lines {
        let mut row = fl.layout.rows.len();
        for block in &fl.blocks {
            row += block.rows() - 1;
            let y = frame.bounds.top() + fl.y + frame.look.line_height * row;
            let height = frame.look.line_height - px(4.);
            let mut x = frame.text_origin().x;
            for (label, event) in [
                (&block.accept, HunkEvent::Accept(block.id)),
                (&block.reject, HunkEvent::Reject(block.id)),
            ] {
                let width = label.width + PILL_PAD * 2.;
                out.push((
                    Bounds::new(point(x, y + px(2.)), size(width, height)),
                    event,
                ));
                x += width + PILL_GAP;
            }
            row += 1;
        }
    }
    out
}

fn paint_block_text(
    fl: &FrameLine,
    frame: &Frame,
    theme: &SpectrumTheme,
    window: &mut Window,
    cx: &mut App,
) {
    let look = &frame.look;
    let origin = frame.text_origin();
    let mut row = fl.layout.rows.len();
    for block in &fl.blocks {
        let text_rows = block.rows() - 1;
        if text_rows > 0 {
            window.paint_quad(fill(
                full_width(frame, fl.y + look.line_height * row, text_rows),
                theme.green_soft,
            ));
        }
        for line in &block.lines {
            gutter_mark(
                frame,
                fl.y + look.line_height * row,
                "+",
                theme.green,
                window,
                cx,
            );
            for shaped in &line.rows {
                let at = origin + point(shaped.x, fl.y + look.line_height * row);
                let _ =
                    shaped
                        .shaped
                        .paint(at, look.line_height, TextAlign::Left, None, window, cx);
                row += 1;
            }
        }
        row += 1;
    }
}

/// Over the text: the block rows, the − marks and the buttons.
pub(super) fn paint_blocks(
    frame: &Frame,
    replaced: &[usize],
    theme: &SpectrumTheme,
    window: &mut Window,
    cx: &mut App,
) {
    for fl in frame.lines.iter().filter(|l| replaced.contains(&l.line)) {
        gutter_mark(frame, fl.y, "−", theme.red, window, cx);
    }
    for fl in frame.lines.iter().filter(|l| !l.blocks.is_empty()) {
        paint_block_text(fl, frame, theme, window, cx);
    }
    let blocks = frame.lines.iter().flat_map(|fl| fl.blocks.iter());
    let labels = blocks.flat_map(|b| [&b.accept, &b.reject]);
    for ((bounds, event), label) in buttons(frame).into_iter().zip(labels) {
        let (fill_colour, ink) = match event {
            HunkEvent::Accept(_) => (theme.green.opacity(0.2), theme.green),
            HunkEvent::Reject(_) => (theme.text_tertiary.opacity(0.14), theme.text_tertiary),
        };
        window.paint_quad(
            fill(bounds, fill_colour)
                .corner_radii(bounds.size.height / 2.)
                .border_widths(px(1.))
                .border_color(ink.opacity(0.35)),
        );
        let at = point(
            bounds.left() + PILL_PAD,
            bounds.top() + (bounds.size.height - frame.look.line_height) / 2.,
        );
        let _ = label.paint(
            at,
            frame.look.line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}
