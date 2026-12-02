//! The vector drawing's tools (Blueprint 9C's palette over 2.8's rail): Select, Point and Vector
//! on the switch; the primitives, the eleven exact constructions and the axes as parts, each with
//! 2.8's small picture of it.

use super::edit::picks;
use crate::scene::{Dash, Paint, Pt, Rect, Shape, Stroke};
use crate::studio::{PaletteGroup, Part, Tool, ToolKind};
use crate::studios::form::words;
use spectrum_ui::i18n::diagram::maths::Key;

pub(super) fn tools() -> Vec<Tool> {
    let tool = |id: &str, label: &str, key, kind| Tool {
        id: id.into(),
        label: words::<Key>(label).into(),
        key,
        kind,
    };
    vec![
        tool("select", "Select", None, ToolKind::Select),
        tool("point", "Point", Some("diagramPoint"), ToolKind::Place),
        tool("vector", "Vector", Some("diagramVector"), ToolKind::Draw),
    ]
}

/// How a tool is used: a click for one that takes one point, a drag for two, and point after
/// point (ended with a double-click or Return) for three or more and for a polygon.
pub(super) fn tool_kind(tool: &str) -> Option<ToolKind> {
    Some(match picks(tool)? {
        1 => ToolKind::Place,
        2 => ToolKind::Draw,
        _ => ToolKind::Trace,
    })
}

/// A piece of a tool's picture, in 2.8's 32 × 28 box.
enum G {
    /// A line through these points: `a` with an arrowhead, `d` dashed, `h` heavy.
    L(&'static [(f32, f32)], &'static str),
    /// A dot, filled or open.
    D(f32, f32, bool),
    /// A circle's arc about a centre: radius, from and to in degrees (y down).
    A(f32, f32, f32, f32, f32),
    T(&'static str),
}

/// The picture in the palette's 40 × 16 box.
fn glyph(pieces: &[G]) -> Vec<Shape> {
    let at = |x: f32, y: f32| Pt::new(4. + x, y * 16. / 28.);
    let stroke = |how: &str| Stroke {
        paint: Paint::Ink,
        width: if how.contains('h') { 3. } else { 1.3 },
        dash: if how.contains('d') {
            Dash::Dashed
        } else {
            Dash::Solid
        },
    };
    pieces
        .iter()
        .map(|piece| match piece {
            G::L(points, how) => Shape::Line {
                points: points.iter().map(|(x, y)| at(*x, *y)).collect(),
                stroke: stroke(how),
                heads: (false, how.contains('a')),
            },
            G::D(x, y, open) => {
                let c = at(*x, *y);
                Shape::Ellipse {
                    rect: Rect::new(c.x - 1.8, c.y - 1.8, 3.6, 3.6),
                    fill: Some(if *open { Paint::Paper } else { Paint::Ink }),
                    stroke: open.then(|| stroke("")),
                }
            }
            G::A(x, y, r, from, to) => Shape::Line {
                points: (0..=12u8)
                    .map(|i| {
                        let t = (from + (to - from) * f32::from(i) / 12.).to_radians();
                        at(x + r * t.cos(), y + r * t.sin())
                    })
                    .collect(),
                stroke: stroke(""),
                heads: (false, false),
            },
            G::T(text) => Shape::Text {
                at: Pt::new(20., 8.),
                text: (*text).to_owned(),
                size: 12.,
                paint: Paint::Ink,
                backed: false,
            },
        })
        .collect()
}

/// `(tool, label, what Find a part also finds it by, its picture)`.
type Entry = (&'static str, &'static str, &'static str, &'static [G]);

const PRIMITIVES: &[Entry] = &[
    (
        "vector",
        "Vector",
        "arrow",
        &[G::L(&[(5., 23.), (26., 6.)], "a"), G::D(5., 23., false)],
    ),
    (
        "segment",
        "Segment",
        "line segment",
        &[
            G::L(&[(5., 23.), (27., 6.)], ""),
            G::D(5., 23., false),
            G::D(27., 6., false),
        ],
    ),
    (
        "line",
        "Line",
        "line through two points",
        &[
            G::L(&[(2., 25.), (30., 3.)], ""),
            G::D(11., 18., false),
            G::D(21., 10., false),
        ],
    ),
    (
        "eqline",
        "From equation",
        "line from its equation ax + by + c = 0 intercepts",
        &[
            G::L(&[(3., 22.), (29., 22.)], ""),
            G::L(&[(7., 26.), (7., 3.)], ""),
            G::L(&[(4., 6.), (28., 25.)], ""),
        ],
    ),
    (
        "circle",
        "Circle",
        "radius",
        &[G::A(16., 14., 10., 0., 360.), G::D(16., 14., false)],
    ),
    (
        "arc",
        "Arc",
        "part of a circle",
        &[G::A(16., 20., 11., -125., -10.), G::D(16., 20., false)],
    ),
    (
        "angle",
        "Angle",
        "theta",
        &[
            G::L(&[(29., 24.), (4., 24.), (22., 6.)], ""),
            G::A(4., 24., 10., -45., 0.),
        ],
    ),
    (
        "right",
        "Right angle",
        "right-angle mark 90 degrees",
        &[
            G::L(&[(28., 24.), (5., 24.), (5., 4.)], ""),
            G::L(&[(5., 17.), (12., 17.), (12., 24.)], ""),
        ],
    ),
    (
        "polygon",
        "Polygon",
        "triangle shape",
        &[G::L(&[(5., 23.), (16., 5.), (28., 19.), (5., 23.)], "")],
    ),
    (
        "highlight",
        "Highlight",
        "highlighted segment projection",
        &[
            G::L(&[(3., 20.), (29., 20.)], ""),
            G::L(&[(6., 20.), (20., 20.)], "h"),
        ],
    ),
    (
        "ticks",
        "Equal ticks",
        "equal-length ticks",
        &[
            G::L(&[(3., 16.), (29., 16.)], ""),
            G::L(&[(14., 11.), (14., 21.)], ""),
            G::L(&[(18., 11.), (18., 21.)], ""),
        ],
    ),
    (
        "drop",
        "Drop to axis",
        "drop to an axis dashed",
        &[
            G::L(&[(3., 24.), (29., 24.)], ""),
            G::L(&[(20., 6.), (20., 24.)], "d"),
            G::D(20., 6., false),
        ],
    ),
    (
        "dropBoth",
        "Drop to both",
        "drop to both axes dotted",
        &[
            G::L(&[(3., 24.), (29., 24.)], ""),
            G::L(&[(6., 27.), (6., 3.)], ""),
            G::L(&[(6., 8.), (22., 8.), (22., 24.)], "d"),
            G::D(22., 8., false),
        ],
    ),
    ("text", "Text", "note label", &[G::T("Aa")]),
];

const CONSTRUCTIONS: &[Entry] = &[
    (
        "mid",
        "Midpoint",
        "middle",
        &[
            G::L(&[(4., 22.), (28., 6.)], ""),
            G::D(4., 22., false),
            G::D(28., 6., false),
            G::D(16., 14., true),
        ],
    ),
    (
        "ratio",
        "Ratio point",
        "point dividing a segment m : n",
        &[
            G::L(&[(4., 22.), (28., 6.)], ""),
            G::D(4., 22., false),
            G::D(28., 6., false),
            G::D(12., 16.7, true),
        ],
    ),
    (
        "foot",
        "Foot / Perp",
        "foot of a projection perpendicular",
        &[
            G::L(&[(3., 24.), (29., 24.)], ""),
            G::L(&[(14., 5.), (14., 24.)], "d"),
            G::D(14., 5., false),
            G::D(14., 24., true),
        ],
    ),
    (
        "sum",
        "Sum u + v",
        "add vectors",
        &[
            G::L(&[(4., 24.), (22., 22.)], "a"),
            G::L(&[(4., 24.), (10., 8.)], "a"),
            G::L(&[(4., 24.), (27., 7.)], "a"),
        ],
    ),
    (
        "diff",
        "Difference v − u",
        "subtract vectors v - u",
        &[
            G::L(&[(4., 24.), (24., 22.)], "a"),
            G::L(&[(4., 24.), (10., 6.)], "a"),
            G::L(&[(24., 22.), (11., 8.)], "ad"),
        ],
    ),
    (
        "meet",
        "Intersection",
        "where two lines cross meet",
        &[
            G::L(&[(3., 24.), (29., 6.)], ""),
            G::L(&[(3., 8.), (29., 22.)], ""),
            G::D(16., 15.3, true),
        ],
    ),
    (
        "scale",
        "Scalar multiple",
        "k times a vector",
        &[
            G::L(&[(4., 24.), (28., 6.)], "a"),
            G::L(&[(4., 24.), (14., 16.5)], "h"),
        ],
    ),
    (
        "place",
        "Translate",
        "vector placed at a point",
        &[
            G::L(&[(4., 24.), (14., 10.)], "a"),
            G::L(&[(16., 24.), (26., 10.)], "ad"),
        ],
    ),
    (
        "reflect",
        "Reflect",
        "reflection in a line mirror",
        &[
            G::L(&[(3., 26.), (29., 2.)], "d"),
            G::D(9., 8., false),
            G::D(23., 20., true),
        ],
    ),
    (
        "parallel",
        "Parallel",
        "parallel through a point",
        &[
            G::L(&[(3., 24.), (29., 12.)], ""),
            G::L(&[(3., 14.), (29., 2.)], ""),
            G::D(14., 9., false),
        ],
    ),
    (
        "perp",
        "Perpendicular",
        "perpendicular through a point",
        &[
            G::L(&[(3., 22.), (29., 22.)], ""),
            G::L(&[(16., 4.), (16., 26.)], ""),
            G::D(16., 10., false),
        ],
    ),
];

const AXES: &[Entry] = &[(
    "axes",
    "2D Cartesian",
    "axes x y grid ticks",
    &[
        G::L(&[(3., 22.), (29., 22.)], "a"),
        G::L(&[(9., 26.), (9., 3.)], "a"),
    ],
)];

pub(super) fn palette() -> Vec<PaletteGroup> {
    let group = |label: &str, entries: &[Entry]| PaletteGroup {
        label: words::<Key>(label).into(),
        parts: entries
            .iter()
            .map(|(tool, label, aliases, pieces)| Part {
                tool: (*tool).to_owned(),
                label: words::<Key>(label).to_owned(),
                glyph: glyph(pieces),
                aliases: vec![(*aliases).to_owned()],
            })
            .collect(),
    };
    vec![
        group("Primitives", PRIMITIVES),
        group("Exact Constructions", CONSTRUCTIONS),
        group("Axes", AXES),
    ]
}
