//! Annotate (2.8's `modes/circuitikz/annotate.ts`): drawings over a figure that never connect —
//! lines and arrows, rectangles, ellipses, crosses, and 2.5's closed shapes with a liquid or solid
//! fill, hatched boundaries, dimensions, the free-surface mark, points and leaders. Written after
//! the figure's own lines (a fill before them), as TikZ any picture takes.

mod canvas;
mod code;
mod edit;
mod geometry;
mod inspect;
pub(crate) mod parse;
mod tools;

use super::{P, num, sets};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt::Write as _;

pub use canvas::item;
pub use code::{code, text_keys};
pub use edit::{flipped, moved, reshape, turned};
pub(crate) use geometry::anchor_for;
pub(crate) use inspect::{colours as colour_field, colours_of};
pub use inspect::{fields, set_field, title};
pub use parse::parse;
pub use tools::{PresetItem, drawn, palette, preset, tool_kind};

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde's signature")]
fn is_false(value: &bool) -> bool {
    !*value
}

/// One annotation, as 2.8's model keeps it (`kind: "annotation"`). Every look left out is the
/// default its comment names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    pub id: String,
    /// `line` through its points; `rect` and `ellipse` in the box of two opposite corners; `cross`
    /// centred on its point; `polygon` closed through its points; `boundary`, a line hatched on
    /// one side; `dimension` from its first point to its second, its line through the third;
    /// `surface`, the ▽ mark standing on its point; `mark`, a dot or cross at its point with a
    /// letter; `leader`, text at its last point with a line to its first.
    pub shape: String,
    pub points: Vec<P>,
    /// A line's bend in degrees: TikZ's bend left (+) or bend right (−) on every segment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<f64>,
    /// A line's arrowheads: `->`, `<-` or `<->`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrows: Option<String>,
    /// `stealth`, `triangle` or `to`; left out: Latex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// `small` or `large`; left out: medium.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_size: Option<String>,
    /// `dashed`, `dotted` or `dash dot`; left out: solid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<String>,
    /// `semithick`, `thick` or `very thick`; left out: the picture's own line width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    /// An xcolor name or mix, or `#rrggbb`; left out: black.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// A rectangle's rounded corners.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rounded: bool,
    /// A rectangle's or ellipse's light fill: this colour at 15 %.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    /// A rectangle's or ellipse's one arrowhead going round: `cw` or `ccw` (a loop current).
    #[serde(rename = "loop", default, skip_serializing_if = "Option::is_none")]
    pub loop_: Option<String>,
    /// A cross's half width in grid steps; left out: 0.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// A closed shape's liquid or solid, behind the parts: `water`, `seawater`, `oil`, `mercury`,
    /// `air` or `concrete`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// The material drawn as a pattern in the line colour, not a tint: `dashes`, `dots`, `hatch`,
    /// `crosshatch` or `stipple`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// A filled shape with no outline.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_outline: bool,
    /// A boundary's hatching on the `left` of the way it was drawn; left out: on the right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch: Option<String>,
    /// A dimension's text, a mark's letter or a leader's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A dimension measured across (`x`) or up (`y`), not along the line between its points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<String>,
    /// A dimension's text in a `gap` in its line, not beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_at: Option<String>,
    /// A mark drawn as a cross, not a dot.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cross: bool,
    /// Which side of a mark its letter goes: `left`, `above` or `below`; left out: right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Anything a later build keeps here.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// The shapes 2.5 added: a drawing with one is file version 5.
const SHAPES_2_5: [&str; 6] = [
    "polygon",
    "boundary",
    "dimension",
    "surface",
    "mark",
    "leader",
];

/// The sets whose drawings list an Annotate tool or preset, by its tool id: a circuit's currents
/// and loops, the fluid mechanics course's surface and points, and the fills and boundaries
/// fluids and materials share. The rest are in every drawing.
fn sets_listing(tool: &str) -> Option<&'static [&'static str]> {
    match tool {
        "annotate:polygon" | "annotate:boundary" => Some(&["spx-fluid", "spx-mat"]),
        "annotate:surface" | "preset:C" | "preset:CP" | "preset:G" | "preset:B" | "preset:M" => {
            Some(&["spx-fluid"])
        }
        "preset:resistance" | "preset:current" | "preset:loop" | "preset:mesh" => {
            Some(&["circuitikz"])
        }
        _ => None,
    }
}

/// Annotate's tool is listed in a drawing with these sets.
pub fn listed(tool: &str, sets: &[String]) -> bool {
    sets_listing(tool).is_none_or(|wanted| wanted.iter().any(|set| sets.iter().any(|s| s == set)))
}

/// A filled shape sits behind the circuit's parts, as a tank's water behind the tank.
pub fn is_behind(a: &Annotation) -> bool {
    a.material.as_deref().is_some_and(|m| !m.is_empty())
}

/// Whether any annotation draws an arrowhead: the picture then loads arrows.meta.
pub fn uses_arrows<'a>(mut all: impl Iterator<Item = &'a Annotation>) -> bool {
    all.any(|a| {
        a.arrows.as_deref().is_some_and(|v| !v.is_empty())
            || a.loop_.as_deref().is_some_and(|v| !v.is_empty())
            || a.shape == "dimension"
    })
}

/// The annotation needs file version 5: a 2.5 shape, a material, a pattern or no outline.
pub fn uses_2_5(a: &Annotation) -> bool {
    SHAPES_2_5.contains(&a.shape.as_str())
        || is_behind(a)
        || a.pattern.as_deref().is_some_and(|v| !v.is_empty())
        || a.no_outline
}

/// The patterns, as the exam papers draw them, in 2.8's order: `(name, label)`.
pub(crate) fn patterns() -> Vec<(&'static str, &'static str)> {
    sets::data("patterns")
        .as_object()
        .map(|all| {
            all.iter()
                .map(|(name, t)| {
                    (
                        name.as_str(),
                        t.get("label").and_then(Value::as_str).unwrap_or(name),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A closed shape's materials, in 2.8's order: `(name, label, tint)`.
pub(crate) fn materials() -> Vec<(&'static str, &'static str, &'static str)> {
    sets::data("materials")
        .as_object()
        .map(|all| {
            all.iter()
                .filter_map(|(name, pair)| {
                    let label = pair.get(0)?.as_str()?;
                    Some((name.as_str(), label, pair.get(1)?.as_str()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The tint the user's notes and the slides give a material (`blue!12` for water).
pub(crate) fn material_tint(material: &str) -> Option<&'static str> {
    materials()
        .into_iter()
        .find(|(name, ..)| *name == material)
        .map(|(.., tint)| tint)
}

/// Annotate's swatches: the course's dark red first, then xcolor's own.
pub(crate) fn swatches() -> Vec<&'static str> {
    sets::data("colours")
        .as_array()
        .map(|all| all.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// The patterns the annotations use, in 2.8's order.
pub fn patterns_used<'a>(all: impl Iterator<Item = &'a Annotation>) -> Vec<&'static str> {
    let used: Vec<&str> = all
        .filter(|a| is_behind(a))
        .filter_map(|a| a.pattern.as_deref())
        .collect();
    patterns()
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| used.contains(name))
        .collect()
}

/// A pattern's declaration, written in the picture that uses it; a second picture in the same
/// document skips it. Empty for a pattern 2.8 doesn't have.
pub fn pattern_definition(pattern: &str) -> String {
    let Some(t) = sets::data("patterns").get(pattern) else {
        return String::new();
    };
    let numbers = |key: &str| -> Vec<Vec<f64>> {
        t.get(key)
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_array)
                    .map(|row| row.iter().filter_map(Value::as_f64).collect())
                    .collect()
            })
            .unwrap_or_default()
    };
    let size = |key: &str| t.get(key).and_then(Value::as_f64).unwrap_or(0.);
    let pt = |x: f64, y: f64| format!("\\pgfqpoint{{{}mm}}{{{}mm}}", num(x), num(y));
    let mut body = String::new();
    let lines = numbers("lines");
    if t.get("lines").is_some() {
        body.push_str("\\pgfsetlinewidth{0.4pt}");
        for l in lines.iter().filter(|l| l.len() == 4) {
            let _ = write!(
                body,
                "\\pgfpathmoveto{{{}}}\\pgfpathlineto{{{}}}",
                pt(l[0], l[1]),
                pt(l[2], l[3])
            );
        }
        body.push_str("\\pgfusepath{stroke}");
    }
    if t.get("dots").is_some() {
        for d in numbers("dots").iter().filter(|d| d.len() == 2) {
            let _ = write!(body, "\\pgfpathcircle{{{}}}{{0.35pt}}", pt(d[0], d[1]));
        }
        body.push_str("\\pgfusepath{fill}");
    }
    if t.get("rings").is_some() {
        body.push_str("\\pgfsetlinewidth{0.3pt}");
        for r in numbers("rings").iter().filter(|r| r.len() == 3) {
            let _ = write!(
                body,
                "\\pgfpathcircle{{{}}}{{{}mm}}",
                pt(r[0], r[1]),
                num(r[2])
            );
        }
        body.push_str("\\pgfusepath{stroke}");
    }
    let (w, h) = (size("w"), size("h"));
    let name = format!("spx {pattern}");
    format!(
        "\\ifcsname pgf@pattern@name@{name}\\endcsname\\else\\pgfdeclarepatternformonly{{{name}}}{{{}}}{{{}}}{{{}}}{{{body}}}\\fi",
        pt(-0.1, -0.1),
        pt(w + 0.1, h + 0.1),
        pt(w, h)
    )
}

#[cfg(test)]
mod tests;
