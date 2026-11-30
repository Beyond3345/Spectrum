//! The vector drawing as 2.8 keeps it (`modes/vectors/model.ts`): points, free or constructed
//! from others, and the things drawn between them, in panels set side by side. Coordinates are in
//! cm with y up, each panel's own; a constructed point is worked out from its parents every time,
//! so it stays exact as they move. This file reads the model; `edit.rs` and `group.rs` change it.

use crate::studios::kit::{P, Thickness};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

mod resolve;

pub(crate) use resolve::{
    Frame, Places, clip_line, intercept_of, placed, right_corners, side_offset,
};

/// Where a label sits, as TikZ names it: above puts the label above the point.
pub(crate) const SIDES: [&str; 8] = [
    "above",
    "above right",
    "right",
    "below right",
    "below",
    "below left",
    "left",
    "above left",
];
/// LaTeX's sizes, `\tiny` to `\Large`, as a label's font.
pub(crate) const FONT_SIZES: [&str; 7] = [
    "tiny",
    "scriptsize",
    "footnotesize",
    "small",
    "normalsize",
    "large",
    "Large",
];
/// An arrow tip, as arrows.meta names them.
pub(crate) const TIPS: [&str; 7] = [
    "none",
    "stealth",
    "latex",
    "to",
    "triangle",
    "open triangle",
    "bar",
];

fn thickness<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Thickness>, D::Error> {
    Ok(match Option::<Value>::deserialize(d)? {
        Some(Value::String(name)) => Some(Thickness::Named(name)),
        Some(Value::Number(n)) => n.as_f64().map(Thickness::Pt),
        _ => None,
    })
}

/// A TikZ dash name, or a custom pattern: on and off lengths in pt.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(crate) enum Dash {
    Named(String),
    Pattern([f64; 2]),
}

/// A label's look; each left out is the document's own (black, normal size).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct TextStyle {
    pub size: Option<String>,
    pub colour: Option<String>,
}

/// A point's label, a line's (with `pos`) or an angle's.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Label {
    #[serde(default)]
    pub text: String,
    /// A side, or `beside` on a line: on whichever side of it is clear.
    pub side: Option<String>,
    /// Extra distance from the point, in pt.
    pub dist: Option<f64>,
    /// 0 at the start to 1 at the end; 0.5 when left out.
    pub pos: Option<f64>,
    #[serde(flatten)]
    pub look: TextStyle,
}

impl Label {
    /// Its side when it has one of its own (not `beside`, not left to the spacing).
    pub fn own_side(&self) -> Option<&str> {
        self.side
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "beside")
    }
}

/// A label that says something.
pub(crate) fn written(label: Option<&Label>) -> Option<&Label> {
    label.filter(|l| !l.text.trim().is_empty())
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Construction {
    Mid {
        a: String,
        b: String,
    },
    /// The point dividing AB with AM : MB = m : n.
    Ratio {
        a: String,
        b: String,
        m: f64,
        n: f64,
        marks: Option<String>,
    },
    /// The foot of the perpendicular from p to the line ab.
    Foot {
        p: String,
        a: String,
        b: String,
    },
    /// The tip of u + v, u and v drawn from o (the panel's origin when left out).
    Sum {
        u: String,
        v: String,
        o: Option<String>,
    },
    Diff {
        u: String,
        v: String,
        o: Option<String>,
    },
    /// Where the lines AB and CD cross; nowhere while they're parallel.
    Meet {
        a: String,
        b: String,
        c: String,
        d: String,
    },
    /// A + k(B − A).
    Scale {
        a: String,
        b: String,
        k: f64,
    },
    Reflect {
        p: String,
        a: String,
        b: String,
    },
    /// p plus AB turned a quarter anticlockwise.
    Perp {
        p: String,
        a: String,
        b: String,
    },
    /// Where a line from its equation crosses the x or y axis.
    Intercept {
        line: String,
        axis: String,
    },
}

impl Construction {
    /// The constructions 2.5 added, which builds up to 2.4 can't place.
    pub const fn newer(&self) -> bool {
        matches!(
            self,
            Self::Meet { .. }
                | Self::Scale { .. }
                | Self::Reflect { .. }
                | Self::Perp { .. }
                | Self::Intercept { .. }
        )
    }

    /// The points a construction is made from (an intercept's line, an item).
    pub fn parents(&self) -> Vec<&str> {
        match self {
            Self::Foot { p, a, b } | Self::Reflect { p, a, b } | Self::Perp { p, a, b } => {
                vec![p, a, b]
            }
            Self::Sum { u, v, o } | Self::Diff { u, v, o } => {
                let mut out = vec![u.as_str(), v.as_str()];
                out.extend(o.as_deref().filter(|o| !o.is_empty()));
                return out;
            }
            Self::Meet { a, b, c, d } => vec![a, b, c, d],
            Self::Intercept { line, .. } => vec![line],
            Self::Mid { a, b } | Self::Ratio { a, b, .. } | Self::Scale { a, b, .. } => vec![a, b],
        }
        .into_iter()
        .map(String::as_str)
        .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct VPoint {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    pub of: Option<Construction>,
    #[serde(default)]
    pub panel: String,
    pub dot: Option<bool>,
    /// The dot's radius in pt; the Style's point size when left out.
    pub size: Option<f64>,
    /// `open` or `cross`; filled when left out.
    pub shape: Option<String>,
    pub colour: Option<String>,
    pub label: Option<Label>,
}

impl VPoint {
    pub fn at(&self) -> P {
        P::new(self.x, self.y)
    }

    pub fn dotted(&self) -> bool {
        self.dot == Some(true)
    }
}

/// How a line is drawn; what's left out is the Style's default, or TikZ's.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Stroke {
    pub colour: Option<String>,
    #[serde(default, deserialize_with = "thickness")]
    pub width: Option<Thickness>,
    pub dash: Option<Dash>,
    /// 0 to 1.
    pub opacity: Option<f64>,
    /// As 2.0 first wrote a dashed line; `dash` takes over once it's set.
    pub dashed: Option<bool>,
}

/// The tips at a line's ends and middle; a vector's end is the Style's tip when left out.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Tips {
    pub start: Option<String>,
    pub end: Option<String>,
    #[serde(rename = "tipSize")]
    pub tip_size: Option<f64>,
    pub middle: Option<bool>,
}

/// vector: an arrow; line: through a and b, out to the panel's frame; highlight: thick and light.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Link {
    pub id: String,
    pub kind: String,
    pub a: String,
    pub b: String,
    #[serde(flatten)]
    pub stroke: Stroke,
    #[serde(flatten)]
    pub tips: Tips,
    pub label: Option<Label>,
    /// 1 to 3 equal-length ticks across its middle.
    pub ticks: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Polygon {
    pub id: String,
    pub points: Vec<String>,
    #[serde(flatten)]
    pub stroke: Stroke,
    pub fill: Option<String>,
    #[serde(rename = "fillOpacity")]
    pub fill_opacity: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Note {
    pub id: String,
    #[serde(default)]
    pub panel: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub text: String,
    #[serde(flatten)]
    pub look: TextStyle,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Axes {
    pub id: String,
    #[serde(default)]
    pub panel: String,
    /// Where each axis's arrow starts and ends.
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub names: Option<[String; 2]>,
    pub ticks: Option<bool>,
    pub origin: Option<bool>,
    pub colour: Option<String>,
    #[serde(default, deserialize_with = "thickness")]
    pub width: Option<Thickness>,
    pub tip: Option<String>,
    /// How far each tick reaches either side of its axis, in cm; 0.08 when left out.
    pub tick: Option<f64>,
    pub step: Option<f64>,
    pub numbers: Option<String>,
    pub grid: Option<bool>,
    #[serde(rename = "gridColour")]
    pub grid_colour: Option<String>,
    #[serde(default, rename = "gridWidth", deserialize_with = "thickness")]
    pub grid_width: Option<Thickness>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct RightMark {
    pub id: String,
    pub at: String,
    pub toward: String,
    pub flip: Option<bool>,
    #[serde(flatten)]
    pub stroke: Stroke,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Drop {
    pub id: String,
    pub from: String,
    /// `x`, `y` or `both`.
    pub axis: String,
    #[serde(flatten)]
    pub stroke: Stroke,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Angle {
    pub id: String,
    pub at: String,
    pub from: String,
    pub to: String,
    /// In cm; 0.6 when left out.
    pub radius: Option<f64>,
    pub label: Option<Label>,
    pub double: Option<bool>,
    pub arrow: Option<bool>,
    #[serde(flatten)]
    pub stroke: Stroke,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Circle {
    pub id: String,
    pub centre: String,
    pub through: String,
    /// With it, only the arc from `through` anticlockwise round to its side.
    pub to: Option<String>,
    pub fill: Option<String>,
    #[serde(rename = "fillOpacity")]
    pub fill_opacity: Option<f64>,
    #[serde(flatten)]
    pub stroke: Stroke,
}

/// The line ax + by + c = 0, out to its panel's frame.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct EqLine {
    pub id: String,
    #[serde(default)]
    pub panel: String,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub label: Option<Label>,
    #[serde(flatten)]
    pub stroke: Stroke,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Link(Link),
    Polygon(Polygon),
    Text(Note),
    Axes(Axes),
    Right(RightMark),
    Drop(Drop),
    Angle(Angle),
    Circle(Circle),
    EqLine(EqLine),
}

impl Item {
    fn read(value: &Value) -> Result<Self, String> {
        fn of<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, String> {
            T::deserialize(value).map_err(|e| e.to_string())
        }
        Ok(match value.get("kind").and_then(Value::as_str) {
            Some("vector" | "segment" | "line" | "highlight") => Self::Link(of(value)?),
            Some("polygon") => Self::Polygon(of(value)?),
            Some("text") => Self::Text(of(value)?),
            Some("axes") => Self::Axes(of(value)?),
            Some("right") => Self::Right(of(value)?),
            Some("drop") => Self::Drop(of(value)?),
            Some("angle") => Self::Angle(of(value)?),
            Some("circle") => Self::Circle(of(value)?),
            Some("eqline") => Self::EqLine(of(value)?),
            other => return Err(format!("an item of kind {other:?}")),
        })
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Link(i) => &i.id,
            Self::Polygon(i) => &i.id,
            Self::Text(i) => &i.id,
            Self::Axes(i) => &i.id,
            Self::Right(i) => &i.id,
            Self::Drop(i) => &i.id,
            Self::Angle(i) => &i.id,
            Self::Circle(i) => &i.id,
            Self::EqLine(i) => &i.id,
        }
    }

    /// As 2.8 names it: a link's own kind (`vector`), `polygon`, `text`…
    pub fn kind(&self) -> &str {
        match self {
            Self::Link(i) => &i.kind,
            Self::Polygon(_) => "polygon",
            Self::Text(_) => "text",
            Self::Axes(_) => "axes",
            Self::Right(_) => "right",
            Self::Drop(_) => "drop",
            Self::Angle(_) => "angle",
            Self::Circle(_) => "circle",
            Self::EqLine(_) => "eqline",
        }
    }

    /// The panel it names (a note's, axes' or a line from its equation's).
    pub fn own_panel(&self) -> Option<&str> {
        match self {
            Self::Text(i) => Some(&i.panel),
            Self::Axes(i) => Some(&i.panel),
            Self::EqLine(i) => Some(&i.panel),
            _ => None,
        }
    }

    /// The points an item stands on.
    pub fn points(&self) -> Vec<&str> {
        match self {
            Self::Link(i) => vec![&i.a, &i.b],
            Self::Polygon(i) => i.points.iter().collect(),
            Self::Right(i) => vec![&i.at, &i.toward],
            Self::Drop(i) => vec![&i.from],
            Self::Angle(i) => vec![&i.at, &i.from, &i.to],
            Self::Circle(i) => {
                let mut out = vec![&i.centre, &i.through];
                out.extend(i.to.as_ref().filter(|to| !to.is_empty()));
                out
            }
            Self::Text(_) | Self::Axes(_) | Self::EqLine(_) => Vec::new(),
        }
        .into_iter()
        .map(String::as_str)
        .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Panel {
    pub id: String,
    /// How far right of the first, in cm, written as the scope's xshift.
    #[serde(default)]
    pub shift: f64,
    /// Written under it: (a).
    pub caption: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VectorModel {
    pub panels: Vec<Panel>,
    pub points: Vec<VPoint>,
    pub items: Vec<Item>,
}

/// `{ panels: [{ id: 'g1', shift: 0 }], points: [], items: [] }`.
pub(crate) fn empty() -> Value {
    serde_json::json!({ "panels": [{ "id": "g1", "shift": 0 }], "points": [], "items": [] })
}

/// A model as 2.8's `asVectors` takes it: an empty one when it isn't a vector drawing, the one
/// panel when it has none.
pub(crate) fn normalised(model: &Value) -> Value {
    if !model.get("points").is_some_and(Value::is_array)
        || !model.get("items").is_some_and(Value::is_array)
    {
        return empty();
    }
    if model
        .get("panels")
        .and_then(Value::as_array)
        .is_some_and(|p| !p.is_empty())
    {
        return model.clone();
    }
    let mut out = empty();
    out["points"] = model["points"].clone();
    out["items"] = model["items"].clone();
    out
}
