//! Annotate's tools and presets (2.8's `panels.tsx` list, `Canvas.tsx` gestures and
//! `presetElements`): what each lists as, how it's used, and what it puts down.

use super::{Annotation, listed, swatches};
use crate::draw::{P, sets};
use crate::i18n::{catalogue, t};
use crate::studio::{PaletteGroup, Part, ToolKind};
use spectrum_ui::i18n::diagram::annotate::Key;

/// Annotate's tools in 2.8's order, before the presets.
const TOOLS: [(&str, Key); 10] = [
    ("annotate:line", Key::LineOrArrow),
    ("annotate:rect", Key::Rectangle),
    ("annotate:ellipse", Key::Ellipse),
    ("annotate:cross", Key::Cross),
    // the fluid mechanics and materials courses' tools
    ("annotate:polygon", Key::LiquidOrSolid),
    ("annotate:boundary", Key::HatchedBoundary),
    ("annotate:dimension", Key::Dimension),
    ("annotate:surface", Key::FreeSurface),
    ("annotate:mark", Key::Point),
    ("annotate:leader", Key::Leader),
];

/// The presets, `(name, label)`, in 2.8's order.
fn presets() -> Vec<(&'static str, &'static str)> {
    sets::data("presets")
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|pair| Some((pair.get(0)?.as_str()?, pair.get(1)?.as_str()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// Annotate's tools and presets a drawing with these sets lists, as one palette group.
pub fn palette(sets: &[String]) -> Vec<PaletteGroup> {
    let tools = TOOLS
        .iter()
        .map(|(tool, label)| ((*tool).to_owned(), t(*label)));
    let presets = presets()
        .into_iter()
        .map(|(name, label)| (format!("preset:{name}"), catalogue(label)));
    let parts: Vec<Part> = tools
        .chain(presets)
        .filter(|(tool, _)| listed(tool, sets))
        .map(|(tool, label)| Part {
            tool,
            label: label.to_owned(),
            glyph: Vec::new(),
            aliases: Vec::new(),
        })
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    vec![PaletteGroup {
        label: t(Key::Annotate).into(),
        parts,
    }]
}

/// How a tool is used: clicked to place, dragged from corner to corner, or clicked point by
/// point.
pub fn tool_kind(tool: &str) -> Option<ToolKind> {
    match tool {
        "annotate:cross" | "annotate:surface" | "annotate:mark" => Some(ToolKind::Place),
        "annotate:rect" | "annotate:ellipse" | "annotate:dimension" => Some(ToolKind::Draw),
        "annotate:line" | "annotate:polygon" | "annotate:boundary" | "annotate:leader" => {
            Some(ToolKind::Trace)
        }
        _ if tool.starts_with("preset:") && presets().iter().any(|(n, _)| tool[7..] == **n) => {
            Some(ToolKind::Place)
        }
        _ => None,
    }
}

fn new(shape: &str, points: Vec<P>) -> Annotation {
    Annotation {
        shape: shape.into(),
        points,
        ..Annotation::default()
    }
}

/// The new annotation a finished click, drag or trace makes with the tool, in 2.8's defaults for
/// it (its `id` left empty): a click with a box tool draws one 2 cm across and 1.5 cm high, with
/// the dimension tool one 2 cm long with its line 0.5 cm to the left of the way it was drawn; a
/// line and a leader are arrows, a polygon is water until told otherwise.
pub fn drawn(tool: &str, points: &[P]) -> Option<Annotation> {
    let first = *points.first()?;
    let last = points.last().copied().unwrap_or(first);
    match tool {
        "annotate:cross" => Some(Annotation {
            width: Some("thick".into()),
            ..new("cross", vec![first])
        }),
        "annotate:mark" => Some(Annotation {
            text: Some("A".into()),
            ..new("mark", vec![first])
        }),
        "annotate:surface" => Some(new("surface", vec![first])),
        "annotate:rect" | "annotate:ellipse" => {
            let corners = if (last.x - first.x).abs() < 1. || (last.y - first.y).abs() < 1. {
                vec![first.plus(P::new(-4., 3.)), first.plus(P::new(4., -3.))]
            } else {
                vec![first, last]
            };
            Some(new(&tool[9..], corners))
        }
        "annotate:dimension" => {
            let end = if first.distance(last) < 1. {
                first.plus(P::new(8., 0.))
            } else {
                last
            };
            let len = first.distance(end);
            let third = P::new(
                f64::midpoint(first.x, end.x) - (end.y - first.y) / len * 2.,
                f64::midpoint(first.y, end.y) + (end.x - first.x) / len * 2.,
            );
            Some(Annotation {
                head_size: Some("small".into()),
                ..new("dimension", vec![first, end, third])
            })
        }
        "annotate:line" | "annotate:polygon" | "annotate:boundary" | "annotate:leader" => {
            traced(&tool[9..], points)
        }
        _ => None,
    }
}

/// A point-by-point shape: a point clicked twice counts once, and a polygon's first point
/// clicked again closes it.
fn traced(shape: &str, points: &[P]) -> Option<Annotation> {
    let mut kept: Vec<P> = Vec::new();
    for p in points {
        if kept.last().is_none_or(|q| q.distance(*p) > 1e-6) {
            kept.push(*p);
        }
    }
    if shape == "polygon" && kept.len() > 3 && kept[0].distance(kept[kept.len() - 1]) < 1e-6 {
        kept.pop();
    }
    if kept.len() < if shape == "polygon" { 3 } else { 2 } {
        return None;
    }
    let mut a = new(shape, kept);
    match shape {
        "line" | "leader" => a.arrows = Some("->".into()),
        "polygon" => a.material = Some("water".into()),
        _ => {}
    }
    Some(a)
}

/// One thing a preset puts down: an annotation, or Text for its label.
#[allow(
    clippy::large_enum_variant,
    reason = "a preset puts down three at most"
)]
#[derive(Clone, Debug, PartialEq)]
pub enum PresetItem {
    Annotation(Annotation),
    Text {
        at: P,
        text: String,
        colour: Option<String>,
        bold: bool,
    },
}

/// A preset's annotations and Text around `centre` (grid steps, y up), in 2.8's order, ids
/// empty. Nothing for a preset 2.8 doesn't have.
pub fn preset(name: &str, centre: P) -> Vec<PresetItem> {
    use PresetItem::Annotation as A;
    if !presets().iter().any(|(n, _)| *n == name) {
        return Vec::new();
    }
    // the course's dark red, RGB 176, 57, 44: the swatches' first
    let red = swatches().first().map_or("red", |c| c).to_owned();
    let pts = |at: &[(f64, f64)]| -> Vec<P> {
        at.iter()
            .map(|(x, y)| centre.plus(P::new(*x, *y)))
            .collect()
    };
    let styled = |shape: &str, at: &[(f64, f64)]| Annotation {
        width: Some("thick".into()),
        colour: Some(red.clone()),
        ..new(shape, pts(at))
    };
    let label = |x: f64, y: f64, text: &str| PresetItem::Text {
        at: centre.plus(P::new(x, y)),
        text: text.into(),
        colour: Some(red.clone()),
        bold: true,
    };
    let plain = |x: f64, y: f64, text: &str| PresetItem::Text {
        at: centre.plus(P::new(x, y)),
        text: text.into(),
        colour: None,
        bold: false,
    };
    let arrow = |at: &[(f64, f64)]| Annotation {
        arrows: Some("->".into()),
        ..styled("line", at)
    };
    match name {
        // a cut on the wire at the centre, and a hooked arrow coming up from below it and along
        // the wire, as the slides draw it
        "resistance" => vec![
            A(styled("cross", &[(0., 0.)])),
            A(arrow(&[(-1., -4.), (-1., -1.), (3., -1.)])),
            label(-1., -5.2, "$R_{\\mathrm{in}}$"),
        ],
        "current" => vec![A(arrow(&[(0., 0.), (4., 0.)])), label(2., 1.4, "$i$")],
        "loop" => vec![
            A(Annotation {
                loop_: Some("cw".into()),
                ..styled("ellipse", &[(-4., -4.), (4., 4.)])
            }),
            label(0., 0., "$i_1$"),
        ],
        "mesh" => vec![
            A(Annotation {
                rounded: true,
                fill: Some("blue".into()),
                loop_: Some("cw".into()),
                ..new("rect", pts(&[(-3., -5.), (3., 5.)]))
            }),
            plain(0., 0., "\\textcircled{1}"),
        ],
        "frame" => vec![
            A(Annotation {
                dash: Some("dashed".into()),
                ..new("rect", pts(&[(-8., -6.), (8., 6.)]))
            }),
            plain(0., 7.2, "Feedback network"),
        ],
        "highlight" => vec![A(Annotation {
            colour: Some("red".into()),
            ..styled("ellipse", &[(-3., -2.), (3., 2.)])
        })],
        // a fluid mechanics course's points: a dot and its letter
        _ => vec![A(Annotation {
            text: Some(name.into()),
            ..new("mark", vec![centre])
        })],
    }
}
