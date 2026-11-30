//! The gutter: diagnostic dots, line numbers, fold chevrons and the nested scope bars.
//!
//! Scope bars are continuous rails, one per nesting level, coloured by depth and rounded where
//! their scope opens and closes. The innermost scope around the cursor is drawn strong, the
//! rest soft (the plan: about 0.9 and 0.5).

use gpui::{
    App, Bounds, Corners, FontWeight, Hsla, PathBuilder, Pixels, TextAlign, TextRun, Window, fill,
    point, px, size,
};
use spectrum_theme::SpectrumTheme;

use crate::model::SharedDocument;
use crate::view::{EditorView, Frame, MarkerKind};
use crate::{MAX_SCOPE_DEPTH, Scope};

const ACTIVE_BAR: f32 = 0.9;
const RESTING_BAR: f32 = 0.5;
/// A bar starts this far below the top of the line that opens its scope, and stops as far
/// above the bottom of the line that closes it, so neighbouring scopes read as separate rails.
const BAR_INSET: Pixels = px(3.);

/// One stretch of a scope bar on a line: where it runs, which ends are rounded, and whether it
/// is the cursor's scope.
struct Piece {
    from: Pixels,
    to: Pixels,
    top: bool,
    foot: bool,
    strong: bool,
}

impl Piece {
    fn new(from: Pixels, to: Pixels, top: bool, foot: bool, strong: bool) -> Self {
        Self {
            from,
            to,
            top,
            foot,
            strong,
        }
    }
}

pub(super) struct GutterLine {
    line: usize,
    y: Pixels,
    height: Pixels,
    current: bool,
    depth: u8,
    /// Bit `level - 1` is set where bar `level` opens or closes on this line.
    opens: u8,
    closes: u8,
    /// `Some(closed)` when a fold starts here.
    fold: Option<bool>,
    marker: Option<MarkerKind>,
    /// Where the line's text ends, for the mark after a closed fold.
    text_end: Pixels,
}

pub(super) struct GutterPaint {
    lines: Vec<GutterLine>,
    active: Option<Scope>,
    show_chevrons: bool,
}

/// Reads what the gutter shows for the lines on screen.
pub(super) fn collect(frame: &Frame, view: &EditorView, document: &SharedDocument) -> GutterPaint {
    let buffer = document.buffer();
    let scopes = document.scopes();
    let cursor_line = buffer
        .offset_to_point(view.selections().primary().head)
        .line;
    let folds = document.folds();
    let markers = &view.decorations().markers;
    let lines = frame
        .lines
        .iter()
        .map(|fl| {
            let depth = scopes.map_or(0, |s| s.depth(fl.line));
            let bits = |test: &dyn Fn(u8) -> bool| {
                (1..=depth)
                    .filter(|level| test(*level))
                    .fold(0u8, |bits, level| bits | 1 << (level - 1))
            };
            let last_row = fl.layout.rows.len() - 1;
            let end_column = fl.layout.row_columns(last_row).end;
            GutterLine {
                line: fl.line,
                y: fl.y,
                height: frame.look.line_height * fl.layout.rows.len(),
                current: fl.line == cursor_line,
                depth,
                opens: bits(&|level| scopes.is_some_and(|s| s.opens(fl.line, level))),
                closes: bits(&|level| scopes.is_some_and(|s| s.closes(fl.line, level))),
                fold: folds
                    .binary_search_by_key(&fl.line, |f| f.start_line)
                    .ok()
                    .map(|_| view.is_folded(fl.line)),
                marker: markers.iter().find(|m| m.line == fl.line).map(|m| m.kind),
                text_end: fl.layout.position(end_column).1,
            }
        })
        .collect();
    GutterPaint {
        lines,
        active: scopes.and_then(|s| s.innermost(cursor_line)),
        show_chevrons: view.gutter_hovered(),
    }
}

pub(super) fn paint(
    frame: &Frame,
    gutter: &GutterPaint,
    theme: &SpectrumTheme,
    window: &mut Window,
    cx: &mut App,
) {
    let look = &frame.look;
    let columns = &frame.gutter;
    let left = frame.bounds.left();
    let top = frame.bounds.top();
    for line in &gutter.lines {
        let y = top + line.y;

        // scope bars: one rail per level
        for level in 1..=line.depth.min(MAX_SCOPE_DEPTH) {
            let bit = 1u8 << (level - 1);
            let (opens, closes) = (line.opens & bit != 0, line.closes & bit != 0);
            let active = gutter.active.filter(|scope| scope.level == level);
            let within = active
                .is_some_and(|scope| (scope.open_line..=scope.close_line).contains(&line.line));
            let bottom = y + line.height;
            let pieces = if opens && closes {
                // `} else {`: one scope ends on this line and the next begins on it
                let middle = y + line.height / 2.;
                let ends = active.is_some_and(|s| s.close_line == line.line);
                let begins = active.is_some_and(|s| s.open_line == line.line);
                [
                    Some(Piece::new(y, middle - px(1.5), false, true, ends)),
                    Some(Piece::new(middle + px(1.5), bottom, true, false, begins)),
                ]
            } else {
                let from = y + if opens { BAR_INSET } else { px(0.) };
                let to = bottom - if closes { BAR_INSET } else { px(0.) };
                let to = to.max(from + px(2.));
                [Some(Piece::new(from, to, opens, closes, within)), None]
            };
            let x = left + columns.bars.0 + columns.bar_pitch * f32::from(level - 1);
            let round = |end: bool| {
                if end { columns.bar_width / 2. } else { px(0.) }
            };
            for Piece {
                from,
                to,
                top,
                foot,
                strong,
            } in pieces.into_iter().flatten()
            {
                // the active editor theme's own rails, so they match the code's colours
                let colour = look
                    .colours
                    .scope_bar(usize::from(level) - 1)
                    .opacity(if strong { ACTIVE_BAR } else { RESTING_BAR });
                window.paint_quad(
                    fill(
                        Bounds::new(point(x, from), size(columns.bar_width, to - from)),
                        colour,
                    )
                    .corner_radii(Corners {
                        top_left: round(top),
                        top_right: round(top),
                        bottom_right: round(foot),
                        bottom_left: round(foot),
                    }),
                );
            }
        }

        // the line number, strong on the cursor's line
        let mut font = look.font.clone();
        if line.current {
            font.weight = FontWeight::BOLD;
        }
        let number = (line.line + 1).to_string();
        let run = TextRun {
            len: number.len(),
            font,
            color: if line.current {
                look.colours.foreground
            } else {
                look.colours.gutter
            },
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(number.into(), look.font_size, &[run], None);
        let at = point(left + columns.number_right - shaped.width(), y);
        let _ = shaped.paint(at, look.line_height, TextAlign::Left, None, window, cx);

        if let Some(kind) = line.marker {
            let colour = match kind {
                MarkerKind::Error => theme.red,
                MarkerKind::Warning => theme.amber,
                MarkerKind::Info => theme.accent,
                MarkerKind::Todo => theme.purple,
            };
            let centre = point(left + columns.dot_x, y + look.line_height / 2.);
            let dot = Bounds::new(centre - point(px(2.5), px(2.5)), size(px(5.), px(5.)));
            window.paint_quad(fill(dot, colour).corner_radii(px(2.5)));
        }

        if let Some(closed) = line.fold
            && (closed || gutter.show_chevrons)
        {
            let centre = point(
                left + (columns.chevron.0 + columns.chevron.1) / 2.,
                y + look.line_height / 2.,
            );
            chevron(centre, closed, look.colours.gutter, window);
            if closed {
                fold_mark(frame, y, line.text_end, theme, window);
            }
        }
    }
}

/// A fold chevron: pointing down when open, right when closed.
fn chevron(centre: gpui::Point<Pixels>, closed: bool, colour: Hsla, window: &mut Window) {
    let (long, short) = (px(3.5), px(1.75));
    let offsets = if closed {
        [(-short, -long), (short, px(0.)), (-short, long)]
    } else {
        [(-long, -short), (px(0.), short), (long, -short)]
    };
    let mut path = PathBuilder::stroke(px(1.3));
    path.move_to(centre + point(offsets[0].0, offsets[0].1));
    path.line_to(centre + point(offsets[1].0, offsets[1].1));
    path.line_to(centre + point(offsets[2].0, offsets[2].1));
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// Three dots in a soft pill after a closed fold's first line: there is more here.
fn fold_mark(
    frame: &Frame,
    y: Pixels,
    text_end: Pixels,
    theme: &SpectrumTheme,
    window: &mut Window,
) {
    let height = frame.look.line_height;
    let pill = Bounds::new(
        frame.text_origin()
            + point(
                text_end + px(6.),
                (y - frame.bounds.top()) + height / 2. - px(6.),
            ),
        size(px(22.), px(12.)),
    );
    window.paint_quad(fill(pill, theme.bg_selected).corner_radii(px(6.)));
    for i in 0..3u8 {
        let dot = Bounds::new(
            pill.origin + point(px(5.5) + px(4.5) * f32::from(i), px(5.)),
            size(px(2.), px(2.)),
        );
        window.paint_quad(fill(dot, theme.text_secondary).corner_radii(px(1.)));
    }
}
