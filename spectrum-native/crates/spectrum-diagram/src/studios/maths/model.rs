//! The vector drawing as 2.8 keeps it (`modes/vectors/model.ts`): points, free or constructed
//! from others, and the things drawn between them, in panels set side by side. Coordinates are in
//! cm with y up, each panel's own; a constructed point is worked out from its parents every time,
//! so it stays exact as they move. This file reads the model; `edit.rs` and `group.rs` change it.

use crate::studios::kit::{P, Thickness};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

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

pub(crate) type Places = HashMap<String, P>;

/// The box a panel's lines run out to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

const NOWHERE: P = P::new(f64::NAN, f64::NAN);

/// A place that's there: a construction with none (parallel lines' meet) is NaN, and is left out
/// of the drawing.
pub(crate) fn placed(p: Option<&P>) -> bool {
    p.is_some_and(|p| p.x.is_finite() && p.y.is_finite())
}

/// The foot of the perpendicular from P to the line AB.
fn foot_of(p: P, a: P, b: P) -> P {
    let d = b.minus(a);
    let len2 = d.x * d.x + d.y * d.y;
    let t = if len2 == 0. {
        0.
    } else {
        ((p.x - a.x) * d.x + (p.y - a.y) * d.y) / len2
    };
    P::new(a.x + t * d.x, a.y + t * d.y)
}

/// Where the line ax + by + c = 0 crosses an axis, or nowhere.
pub(crate) fn intercept_of(a: f64, b: f64, c: f64, axis: &str) -> P {
    let k = if axis == "x" { a } else { b };
    if k.abs() < 1e-12 {
        NOWHERE
    } else if axis == "x" {
        P::new(-c / k, 0.)
    } else {
        P::new(0., -c / k)
    }
}

/// The line through A and B cut off at a frame, from the end behind A to the end past B; `None`
/// when A and B meet.
pub(crate) fn clip_line(a: P, b: P, frame: Frame) -> Option<(P, P)> {
    let d = b.minus(a);
    if d.x.hypot(d.y) < 1e-9 {
        return None;
    }
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (p, q, min, max) in [
        (a.x, d.x, frame.min_x, frame.max_x),
        (a.y, d.y, frame.min_y, frame.max_y),
    ] {
        if q.abs() < 1e-12 {
            continue;
        }
        let (t1, t2) = ((min - p) / q, (max - p) / q);
        lo = lo.max(t1.min(t2));
        hi = hi.min(t1.max(t2));
    }
    if lo > hi {
        return Some((a, b));
    }
    Some((
        P::new(a.x + lo * d.x, a.y + lo * d.y),
        P::new(a.x + hi * d.x, a.y + hi * d.y),
    ))
}

/// A right-angle mark's three corners, 0.35 along each side.
pub(crate) fn right_corners(at: P, toward: P, flip: bool) -> [P; 3] {
    let s = 0.35;
    let len = match at.dist(toward) {
        0. => 1.,
        len => len,
    };
    let u = P::new((toward.x - at.x) / len, (toward.y - at.y) / len);
    let n = if flip {
        P::new(u.y, -u.x)
    } else {
        P::new(-u.y, u.x)
    };
    [
        P::new(at.x + s * u.x, at.y + s * u.y),
        P::new(at.x + s * (u.x + n.x), at.y + s * (u.y + n.y)),
        P::new(at.x + s * n.x, at.y + s * n.y),
    ]
}

/// A unit offset towards a side, y up.
pub(crate) fn side_offset(side: &str) -> P {
    let x = if side.contains("left") {
        -1.
    } else if side.contains("right") {
        1.
    } else {
        0.
    };
    let y = if side.contains("above") {
        1.
    } else if side.contains("below") {
        -1.
    } else {
        0.
    };
    P::new(x, y)
}

struct Resolver<'a> {
    by_id: HashMap<&'a str, &'a VPoint>,
    lines: HashMap<&'a str, &'a EqLine>,
    places: Places,
    placing: HashSet<&'a str>,
}

impl<'a> Resolver<'a> {
    fn at(&mut self, id: &str) -> P {
        if let Some(known) = self.places.get(id) {
            return *known;
        }
        let Some((&key, &p)) = self.by_id.get_key_value(id) else {
            return P::default();
        };
        let parents_there = p.of.as_ref().is_some_and(|of| match of {
            Construction::Intercept { line, .. } => self.lines.contains_key(line.as_str()),
            of => of.parents().iter().all(|id| self.by_id.contains_key(id)),
        });
        // a loop (never made by the tools) leaves the point where it was
        let place = match &p.of {
            Some(of) if !self.placing.contains(key) && parents_there => {
                self.placing.insert(key);
                let place = self.construct(of);
                self.placing.remove(key);
                place
            }
            _ => p.at(),
        };
        self.places.insert(key.to_owned(), place);
        place
    }

    /// Where a construction puts its point, from its parents' places (and an intercept's line).
    fn construct(&mut self, c: &'a Construction) -> P {
        let from = |o: &Option<String>, this: &mut Self| match o.as_deref() {
            Some(o) if !o.is_empty() => this.at(o),
            _ => P::default(),
        };
        match c {
            Construction::Mid { a, b } => {
                let (a, b) = (self.at(a), self.at(b));
                P::new((a.x + b.x) / 2., (a.y + b.y) / 2.)
            }
            Construction::Ratio { a, b, m, n, .. } => {
                let (a, b) = (self.at(a), self.at(b));
                let t = if m + n == 0. { 0.5 } else { m / (m + n) };
                P::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
            }
            Construction::Foot { p, a, b } => foot_of(self.at(p), self.at(a), self.at(b)),
            Construction::Sum { u, v, o } => {
                let o = from(o, self);
                let (u, v) = (self.at(u), self.at(v));
                P::new(u.x + v.x - o.x, u.y + v.y - o.y)
            }
            Construction::Diff { u, v, o } => {
                let o = from(o, self);
                let (u, v) = (self.at(u), self.at(v));
                P::new(o.x + v.x - u.x, o.y + v.y - u.y)
            }
            Construction::Meet { a, b, c, d } => {
                let (a, b, c, d) = (self.at(a), self.at(b), self.at(c), self.at(d));
                let (r, s) = (b.minus(a), d.minus(c));
                let cross = r.x * s.y - r.y * s.x;
                if cross.abs() < 1e-12 * (r.x.hypot(r.y) * s.x.hypot(s.y)).max(1.) {
                    return NOWHERE;
                }
                let t = ((c.x - a.x) * s.y - (c.y - a.y) * s.x) / cross;
                P::new(a.x + t * r.x, a.y + t * r.y)
            }
            Construction::Scale { a, b, k } => {
                let (a, b) = (self.at(a), self.at(b));
                P::new(a.x + k * (b.x - a.x), a.y + k * (b.y - a.y))
            }
            Construction::Reflect { p, a, b } => {
                let p = self.at(p);
                let f = foot_of(p, self.at(a), self.at(b));
                P::new(2. * f.x - p.x, 2. * f.y - p.y)
            }
            Construction::Perp { p, a, b } => {
                let (p, a, b) = (self.at(p), self.at(a), self.at(b));
                P::new(p.x - (b.y - a.y), p.y + (b.x - a.x))
            }
            Construction::Intercept { line, axis } => self
                .lines
                .get(line.as_str())
                .map_or(NOWHERE, |l| intercept_of(l.a, l.b, l.c, axis)),
        }
    }
}

impl VectorModel {
    /// A model read back from a drawing; `Err` says what in it isn't a vector drawing's.
    pub fn read(model: &Value) -> Result<Self, String> {
        let model = normalised(model);
        let list = |key: &str| model[key].as_array().map_or(&[][..], Vec::as_slice);
        Ok(Self {
            panels: list("panels")
                .iter()
                .map(|p| Panel::deserialize(p).map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?,
            points: list("points")
                .iter()
                .map(|p| VPoint::deserialize(p).map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?,
            items: list("items")
                .iter()
                .map(Item::read)
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn point(&self, id: &str) -> Option<&VPoint> {
        self.points.iter().find(|p| p.id == id)
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id() == id)
    }

    pub fn first_panel(&self) -> &str {
        self.panels.first().map_or("g1", |p| p.id.as_str())
    }

    pub fn shift_of(&self, panel: &str) -> f64 {
        self.panels
            .iter()
            .find(|p| p.id == panel)
            .map_or(0., |p| p.shift)
    }

    /// Every point's place in its panel, constructed ones from their parents (a point whose
    /// parents are gone stays where it was).
    pub fn resolve(&self) -> Places {
        let mut resolver = Resolver {
            by_id: HashMap::new(),
            lines: HashMap::new(),
            places: Places::new(),
            placing: HashSet::new(),
        };
        // the last of two points with one id is the one found, as a JavaScript Map keeps it
        for p in &self.points {
            resolver.by_id.insert(&p.id, p);
        }
        for item in &self.items {
            if let Item::EqLine(line) = item {
                resolver.lines.insert(&line.id, line);
            }
        }
        for p in &self.points {
            resolver.at(&p.id);
        }
        resolver.places
    }

    /// The panel a thing is in: its own, or its first point's.
    pub fn panel_of<'a>(&'a self, item: &'a Item) -> &'a str {
        if let Some(panel) = item.own_panel() {
            return panel;
        }
        item.points()
            .first()
            .and_then(|first| self.point(first))
            .map_or_else(|| self.first_panel(), |p| p.panel.as_str())
    }

    fn axes_of(&self, panel: &str) -> Option<&Axes> {
        self.items.iter().find_map(|i| match i {
            Item::Axes(axes) if axes.panel == panel => Some(axes),
            _ => None,
        })
    }

    pub fn has_axes(&self, panel: &str) -> bool {
        self.axes_of(panel).is_some()
    }

    /// The box a panel's lines run out to: its axes when it has them, otherwise its points with a
    /// centimetre round them.
    pub fn frame_of(&self, panel: &str, places: &Places) -> Frame {
        if let Some(axes) = self.axes_of(panel) {
            return Frame {
                min_x: axes.x[0].min(axes.x[1]),
                max_x: axes.x[0].max(axes.x[1]),
                min_y: axes.y[0].min(axes.y[1]),
                max_y: axes.y[0].max(axes.y[1]),
            };
        }
        // not a point that's only there to aim a line (a parallel's or perpendicular's), which
        // would stretch the line
        let mut used: HashSet<&str> = HashSet::new();
        for item in self.items.iter().filter(|i| i.kind() != "line") {
            used.extend(item.points());
        }
        for of in self.points.iter().filter_map(|p| p.of.as_ref()) {
            used.extend(of.parents());
        }
        let aims = |p: &VPoint| {
            p.of.is_some()
                && !p.dotted()
                && written(p.label.as_ref()).is_none()
                && !used.contains(p.id.as_str())
        };
        let pts: Vec<P> = self
            .points
            .iter()
            .filter(|p| p.panel == panel && !aims(p))
            .filter_map(|p| places.get(&p.id).copied())
            .filter(|p| placed(Some(p)))
            .collect();
        if pts.is_empty() {
            return Frame {
                min_x: -1.,
                max_x: 1.,
                min_y: -1.,
                max_y: 1.,
            };
        }
        let fold = |pick: fn(&P) -> f64, start: f64, best: fn(f64, f64) -> f64| {
            pts.iter().map(pick).fold(start, best)
        };
        Frame {
            min_x: fold(|p| p.x, f64::INFINITY, f64::min) - 1.,
            max_x: fold(|p| p.x, f64::NEG_INFINITY, f64::max) + 1.,
            min_y: fold(|p| p.y, f64::INFINITY, f64::min) - 1.,
            max_y: fold(|p| p.y, f64::NEG_INFINITY, f64::max) + 1.,
        }
    }

    /// The drawing has what 2.5 added to what a drawing saves (the constructions, angles, circles,
    /// lines from equations, drops to both axes, equal-length ticks, a label beside its arrow or a
    /// vector notation), which builds up to 2.4 would save without, so it's file version 5.
    pub fn needs_version_5(&self, style: &serde_json::Map<String, Value>) -> bool {
        style
            .get("notation")
            .and_then(Value::as_str)
            .is_some_and(|n| n != "bold")
            || self
                .points
                .iter()
                .any(|p| p.of.as_ref().is_some_and(Construction::newer))
            || self.items.iter().any(|i| match i {
                Item::Angle(_) | Item::Circle(_) | Item::EqLine(_) => true,
                Item::Drop(drop) => drop.axis == "both",
                Item::Link(link) => {
                    link.ticks.is_some_and(|t| t != 0. && !t.is_nan())
                        || link.label.as_ref().and_then(|l| l.side.as_deref()) == Some("beside")
                }
                _ => false,
            })
    }
}
