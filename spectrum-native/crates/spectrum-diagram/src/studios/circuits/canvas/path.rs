//! A part between two points on the canvas (2.8's `drawPath` and `markSketch`): its leads and
//! symbol, its label and value, and its voltage, current and flow sketched where circuitikz puts
//! them.

use super::{Canvas, FONT_PX, GHOST, Sketch, WIRE, onto, size_of, span};
use crate::draw::text::plain;
use crate::draw::{GRID_CM, Outline, P};
use crate::scene::{Item, Paint, Port, Rect, Shape};
use crate::studios::circuits::geometry::{PathFrame, path_frame};
use crate::studios::circuits::labels::{
    MarkAt, MarkLayout, Marks, SignsAt, mark_layout, path_label_at, plus_at_start,
};
use crate::studios::circuits::model::{CataloguePart, Element, Mark, PathPart};
use crate::studios::circuits::style::{DEFAULT_LENGTH, VOLTAGE_SHIFT};

/// A part's frame, its symbol's length along it and its outline, as its size draws them.
struct Placed {
    frame: PathFrame,
    glyph: f64,
    outline: Outline,
    size: f64,
}

fn placed(canvas: &Canvas, el: &PathPart, part: &CataloguePart) -> Placed {
    let (a, b) = (canvas.locator.pos(&el.a), canvas.locator.pos(&el.b));
    let size = el.size.filter(|s| *s != 0.).unwrap_or(1.);
    let length = canvas.shapes.shape(&el.kind, &el.options).length;
    Placed {
        frame: path_frame(a, b),
        glyph: length.unwrap_or(4.) * size,
        outline: canvas.shapes.outline(part, &el.options),
        size,
    }
}

fn along(frame: &PathFrame, d: f64) -> P {
    P::new(frame.mid.x + frame.u.x * d, frame.mid.y + frame.u.y * d)
}

/// The box a part's symbol covers on the canvas, for the labels to keep off.
pub(super) fn symbol_span(canvas: &Canvas, el: &PathPart, part: &CataloguePart) -> (P, P) {
    let at = placed(canvas, el, part);
    let n = P::new(-at.frame.u.y, at.frame.u.x);
    let (low, high) = if el.mirror {
        (-at.outline.max_y, -at.outline.min_y)
    } else {
        (at.outline.min_y, at.outline.max_y)
    };
    let corner = |d: f64, across: f64| {
        let p = along(&at.frame, d);
        P::new(p.x + n.x * across * at.size, p.y + n.y * across * at.size)
    };
    let half = at.glyph / 2.;
    span(&[
        corner(-half, low),
        corner(half, low),
        corner(half, high),
        corner(-half, high),
    ])
}

/// What sketching a mark needs of its part: where it runs, its symbol's length, and where a text
/// beside the symbol's middle goes.
struct MarkPlace<'a> {
    frame: &'a PathFrame,
    glyph: f64,
    size: f64,
    besides: &'a dyn Fn(i8, &str) -> P,
}

/// A voltage sketched with + and −: the signs beside the leads as circuitikz sets them and the
/// name beside the symbol's middle; between two points, on the line.
// ponytail: a source's signs and the generic kinds' .4 are taken as the rest; the preview has
// them exactly
fn voltage_signs(
    canvas: &mut Canvas,
    sketch: &mut Sketch,
    mark: &Mark,
    place: &MarkPlace,
    layout: &MarkLayout,
) {
    let f = place.frame;
    let n = P::new(-f.u.y, f.u.x);
    let side = if layout.voltage == 0 {
        -1.
    } else {
        f64::from(layout.voltage)
    };
    let off = |p: P, d: f64| P::new(p.x + n.x * d * side, p.y + n.y * d * side);
    let rlen = canvas.style.length.unwrap_or(DEFAULT_LENGTH) / GRID_CM * place.size;
    let lead = (f.length - place.glyph).max(0.) / 2.;
    let on_side = layout.voltage != 0;
    #[allow(clippy::cast_possible_truncation, reason = "1 or -1")]
    let side_key = side as i8;
    let beside = layout.signs_at == SignsAt::Beside;
    let name = if on_side {
        off(
            (place.besides)(side_key, &mark.text),
            VOLTAGE_SHIFT * 0.08 * rlen,
        )
    } else {
        f.mid
    };
    let reach = if beside {
        place.glyph * 0.35
    } else {
        f.length / 2. - rlen / 16. - 0.5 * (lead - rlen / 16.).max(0.)
    };
    let sign = size_of("+", FONT_PX);
    let clear = if !on_side {
        0.
    } else if beside {
        (place.besides)(side_key, "+").distance(f.mid)
    } else {
        (1. + VOLTAGE_SHIFT) * 0.08 * rlen + f64::midpoint(n.x.abs() * sign.w, n.y.abs() * sign.h)
    };
    let ends = [off(along(f, -reach), clear), off(along(f, reach), clear)];
    let (plus, minus) = if plus_at_start(canvas.style.voltage_dir, mark.dir.as_deref()) {
        (ends[0], ends[1])
    } else {
        (ends[1], ends[0])
    };
    let away = P::new(n.x * side, n.y * side);
    if layout.signs_at != SignsAt::Inside {
        sketch.label(&mut canvas.taken, plus, "+", FONT_PX, away);
        sketch.label(&mut canvas.taken, minus, "−", FONT_PX, away);
    }
    sketch.label(&mut canvas.taken, name, &mark.text, FONT_PX, away);
}

/// A voltage as an arrow beside the part, a current's arrow on a lead, or a flow's beside it: in
/// the middle of the lead before or after the symbol.
fn arrow(
    canvas: &mut Canvas,
    sketch: &mut Sketch,
    mark: &Mark,
    kind: char,
    place: &MarkPlace,
    at: MarkAt,
) {
    let f = place.frame;
    let n = P::new(-f.u.y, f.u.x);
    let side = f64::from(at.side);
    let way = if at.back { -1. } else { 1. };
    let off = |p: P, d: f64| P::new(p.x + n.x * d * side, p.y + n.y * d * side);
    let step = |p: P, d: f64| P::new(p.x + f.u.x * d, p.y + f.u.y * d);
    let away = P::new(n.x * side, n.y * side);
    let rlen = canvas.style.length.unwrap_or(DEFAULT_LENGTH) / GRID_CM * place.size;
    let lead = (f.length - place.glyph).max(0.) / 2.;
    if kind == 'v' {
        let half = (place.glyph / 2.).max(1.5);
        let (from, to) = (
            off(along(f, -half * way), 3.),
            off(along(f, half * way), 3.),
        );
        sketch.line(&[from, to], WIRE, (false, true));
        sketch.label(
            &mut canvas.taken,
            off(f.mid, 3.9),
            &mark.text,
            FONT_PX,
            away,
        );
        return;
    }
    let before = if at.start { -1. } else { 1. };
    let middle = along(f, before * (place.glyph / 2. + lead / 2.));
    if kind == 'f' {
        // circuitikz's flow/offset, 0.2 Rlen off the line
        let half = (lead / 2.).clamp(0.6, 1.5);
        let gap = 0.2 * rlen;
        let (from, to) = (
            off(step(middle, -half * way), gap),
            off(step(middle, half * way), gap),
        );
        sketch.line(&[from, to], WIRE, (false, true));
        sketch.label(
            &mut canvas.taken,
            off(middle, gap + 0.9),
            &mark.text,
            FONT_PX,
            away,
        );
        return;
    }
    let (tip, back) = (step(middle, 0.6 * way), step(middle, -0.6 * way));
    sketch.polygon(
        &[
            tip,
            P::new(back.x + n.x * 0.45, back.y + n.y * 0.45),
            P::new(back.x - n.x * 0.45, back.y - n.y * 0.45),
        ],
        Some(Paint::Ink),
        None,
    );
    sketch.label(
        &mut canvas.taken,
        off(middle, 1.5),
        &mark.text,
        FONT_PX,
        away,
    );
}

/// A wire segment's current and flow, on its first leg.
pub(super) fn marks_on_a_wire(
    canvas: &mut Canvas,
    sketch: &mut Sketch,
    frame: &PathFrame,
    marks: (Option<&Mark>, Option<&Mark>),
    layout: &MarkLayout,
) {
    let mid = frame.mid;
    let place = MarkPlace {
        frame,
        glyph: 0.,
        size: 1.,
        besides: &|_, _| mid,
    };
    if let (Some(mark), Some(at)) = (marks.0, layout.current) {
        arrow(canvas, sketch, mark, 'i', &place, at);
    }
    if let (Some(mark), Some(at)) = (marks.1, layout.flow) {
        arrow(canvas, sketch, mark, 'f', &place, at);
    }
}

/// A pole at an end: a dot, or a ring.
fn pole(at: P, kind: &str) -> Option<Shape> {
    let on = at.on_canvas();
    let rect = Rect::new(on.x - 0.25, on.y - 0.25, 0.5, 0.5);
    match kind {
        "*" => Some(Shape::Ellipse {
            rect,
            fill: Some(Paint::Ink),
            stroke: None,
        }),
        "o" => Some(Shape::Ellipse {
            rect,
            fill: Some(Paint::Paper),
            stroke: Some(WIRE),
        }),
        _ => None,
    }
}

/// The part's label and value: each beside the symbol, or together as two lines when a voltage
/// takes the other side.
fn texts(
    canvas: &mut Canvas,
    sketch: &mut Sketch,
    el: &PathPart,
    at: &Placed,
    layout: &MarkLayout,
) {
    let n = P::new(-at.frame.u.y, at.frame.u.x);
    let away = |side: i8| P::new(n.x * f64::from(side), n.y * f64::from(side));
    let label = el
        .label
        .as_ref()
        .map(|l| l.text.as_str())
        .filter(|t| !t.trim().is_empty());
    let value = el.value.as_deref().filter(|v| !v.trim().is_empty());
    if let (true, Some(label), Some(value)) = (layout.stacked, label, value) {
        let (top, bottom) = (size_of(label, FONT_PX), size_of(value, FONT_PX));
        let both = crate::studios::circuits::labels::TextSize {
            w: top.w.max(bottom.w),
            h: top.h + bottom.h,
        };
        let c = path_label_at(el, &at.frame, &at.outline, layout.label, both);
        let c = canvas.taken.place(c, both, away(layout.label));
        sketch.text(P::new(c.x, c.y + bottom.h / 2.), label, FONT_PX, Paint::Ink);
        sketch.text(P::new(c.x, c.y - top.h / 2.), value, FONT_PX, Paint::Ink);
        return;
    }
    for (text, side) in [(label, layout.label), (value, layout.value)] {
        if let Some(text) = text {
            let c = path_label_at(el, &at.frame, &at.outline, side, size_of(text, FONT_PX));
            sketch.label(&mut canvas.taken, c, text, FONT_PX, away(side));
        }
    }
}

pub(super) fn item(
    canvas: &mut Canvas,
    el: &Element,
    path: &PathPart,
    part: &CataloguePart,
) -> Item {
    let mut sketch = Sketch::new();
    let at = placed(canvas, path, part);
    let frame = at.frame;
    let (a, b) = (canvas.locator.pos(&path.a), canvas.locator.pos(&path.b));
    let (start, end) = (along(&frame, -at.glyph / 2.), along(&frame, at.glyph / 2.));
    let open = part.tikz == "open";
    let n = P::new(-frame.u.y, frame.u.x);
    if open {
        sketch.line(&[a, b], GHOST, (false, false));
    } else {
        if frame.length > at.glyph {
            sketch.line(&[a, start], WIRE, (false, false));
            sketch.line(&[end, b], WIRE, (false, false));
        }
        if let Some(symbol) = canvas.shapes.symbol(&path.kind, &path.options) {
            let angle = frame.u.y.atan2(frame.u.x).to_degrees();
            sketch.symbol(
                &symbol,
                &onto(frame.mid, angle, (path.invert, path.mirror), at.size),
            );
        } else {
            let corner = |p: P, across: f64| P::new(p.x + n.x * across, p.y + n.y * across);
            sketch.polygon(
                &[
                    corner(start, -0.8),
                    corner(start, 0.8),
                    corner(end, 0.8),
                    corner(end, -0.8),
                ],
                None,
                Some(GHOST),
            );
        }
    }
    let layout = mark_layout(&Marks::from(path), canvas.style);
    texts(canvas, &mut sketch, path, &at, &layout);
    let outline = at.outline;
    let besides =
        |side: i8, tex: &str| path_label_at(path, &frame, &outline, side, size_of(tex, FONT_PX));
    let place = MarkPlace {
        frame: &frame,
        glyph: at.glyph,
        size: at.size,
        besides: &besides,
    };
    if let Some(mark) = path.voltage.as_ref().filter(|m| !m.text.trim().is_empty()) {
        if canvas.style.signs() {
            voltage_signs(canvas, &mut sketch, mark, &place, &layout);
        } else {
            let side = if layout.voltage == 0 {
                -1
            } else {
                layout.voltage
            };
            let at = MarkAt {
                side,
                start: false,
                back: false,
                moved: false,
            };
            arrow(canvas, &mut sketch, mark, 'v', &place, at);
        }
    }
    if let (Some(mark), Some(at)) = (path.current.as_ref(), layout.current) {
        arrow(canvas, &mut sketch, mark, 'i', &place, at);
    }
    if let (Some(mark), Some(at)) = (path.flow.as_ref(), layout.flow) {
        arrow(canvas, &mut sketch, mark, 'f', &place, at);
    }
    if let Some(text) = path
        .text
        .as_deref()
        .filter(|t| part.text && !plain(t).trim().is_empty())
    {
        sketch.text(frame.mid, text, FONT_PX, Paint::Ink);
    }
    let (from, to) = path.poles.clone().unwrap_or_default();
    sketch.shapes.extend(pole(a, &from));
    sketch.shapes.extend(pole(b, &to));
    // taken anywhere along it and across its symbol
    let (lo, hi) = symbol_span(canvas, path, part);
    let reach = [
        P::new(a.x - n.x.abs(), a.y - n.y.abs()),
        P::new(b.x + n.x.abs(), b.y + n.y.abs()),
        lo,
        hi,
    ];
    let ports = canvas
        .locator
        .pins(el)
        .into_iter()
        .map(|pin| Port {
            id: pin.pin,
            at: pin.at.on_canvas(),
        })
        .collect();
    Item {
        id: path.id.clone(),
        bounds: Rect::around(&[a, b, reach[0], reach[1], lo, hi].map(P::on_canvas))
            .unwrap_or(Rect::new(0., 0., 0., 0.)),
        shapes: sketch.shapes,
        ports,
        handles: vec![
            Port {
                id: "0".into(),
                at: a.on_canvas(),
            },
            Port {
                id: "1".into(),
                at: b.on_canvas(),
            },
        ],
        line: false,
    }
}
