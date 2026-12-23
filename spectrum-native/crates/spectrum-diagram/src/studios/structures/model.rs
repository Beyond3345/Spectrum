//! The structure drawing as 2.8 keeps it (`structures/model.ts`): nodes, and the parts that hang
//! on them (members, supports, loads and notes), in the drawing's length unit with y up. Read
//! from the drawing's JSON as leniently as 2.8 read it: a part of a kind this build doesn't know
//! is passed over, and a number that isn't one is 0.

use crate::studios::kit::P;
use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SNode {
    pub id: String,
    pub at: P,
    /// A letter shown beside it, and used in member names (`F_AB`).
    pub name: Option<String>,
    /// An internal hinge: every member end here turns freely.
    pub hinge: bool,
    /// An internal shear release.
    pub shear: bool,
}

/// A part's own colour and line thickness, as typed; left out, it draws as it always has.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Look {
    pub colour: Option<String>,
    pub width: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bend {
    pub sag: f64,
    pub sbend: bool,
    /// The straight axis between its joints drawn faint and dashed, with the sag marked.
    pub ghost: bool,
    /// The sag mark's text; `None` is δ, and empty no mark.
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Member {
    pub id: String,
    pub a: String,
    pub b: String,
    /// A truss bar: pinned at both ends, carrying force along its length only.
    pub bar: bool,
    pub release: Option<[bool; 2]>,
    pub ei: Option<f64>,
    pub ea: Option<f64>,
    pub bend: Option<Bend>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Support {
    pub id: String,
    pub node: String,
    /// `pin`, `roller`, `fixed`, `guided`, `spring` or `rotspring`.
    pub kind: String,
    /// Degrees the symbol is turned anticlockwise; 0 sits under the node.
    pub angle: f64,
    pub k: Option<f64>,
    pub settle: Option<f64>,
    pub look: Look,
}

/// Where a point load or moment acts: a node, or a distance along a member from its a end.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place {
    Node(String),
    Member(String, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Force {
    pub id: String,
    pub on: Place,
    pub value: f64,
    /// The way it pushes, in degrees: −90 is down.
    pub angle: f64,
    pub perp: bool,
    pub label: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Moment {
    pub id: String,
    pub on: Place,
    pub value: f64,
    pub cw: bool,
    pub label: Option<String>,
    pub look: Look,
}

/// A distributed load from `from` to `to` along its member, w1 there rising or falling to w2.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dist {
    pub id: String,
    pub member: String,
    pub from: f64,
    pub to: f64,
    pub w1: f64,
    pub w2: f64,
    pub angle: f64,
    pub perp: bool,
    /// Per length of the horizontal projection (snow on a rafter).
    pub projected: bool,
    pub label: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dimension {
    pub id: String,
    pub a: String,
    pub b: String,
    /// `h`, `v` or `aligned`.
    pub dir: String,
    pub offset: f64,
    pub label: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Note {
    pub id: String,
    pub at: P,
    pub text: String,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AngleArc {
    pub id: String,
    pub node: String,
    pub from: f64,
    pub to: f64,
    pub label: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cut {
    pub id: String,
    pub p: P,
    pub q: P,
    pub flip: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part {
    Member(Member),
    Support(Support),
    Force(Force),
    Moment(Moment),
    Dist(Dist),
    Dim(Dimension),
    Note(Note),
    Angle(AngleArc),
    Axes { id: String, at: P },
    Cut(Cut),
}

impl Part {
    pub fn id(&self) -> &str {
        match self {
            Self::Member(p) => &p.id,
            Self::Support(p) => &p.id,
            Self::Force(p) => &p.id,
            Self::Moment(p) => &p.id,
            Self::Dist(p) => &p.id,
            Self::Dim(p) => &p.id,
            Self::Note(p) => &p.id,
            Self::Angle(p) => &p.id,
            Self::Axes { id, .. } => id,
            Self::Cut(p) => &p.id,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Model {
    pub nodes: Vec<SNode>,
    pub parts: Vec<Part>,
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn opt_text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// A label typed: `p.label || …` in 2.8, so an empty one is none.
fn label(value: &Value) -> Option<String> {
    opt_text(value, "label").filter(|l| !l.is_empty())
}

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.)
}

/// A distributed load's near or far end and its value there: "From" may be typed past "To".
fn dist_end(value: &Value, far: bool) -> (f64, f64) {
    let ends = [("from", "w1"), ("to", "w2")].map(|(at, w)| (number(value, at), number(value, w)));
    ends[usize::from(far != (ends[0].0 > ends[1].0))]
}

fn opt_number(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

/// JavaScript's truthiness, for a flag kept as `true` (or left out).
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(on)) => *on,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0. && !n.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn flag(value: &Value, key: &str) -> bool {
    truthy(value.get(key))
}

fn look(value: &Value) -> Look {
    Look {
        colour: opt_text(value, "colour"),
        width: value.get("width").cloned(),
    }
}

fn place(value: &Value) -> Place {
    let on = value.get("on").unwrap_or(&Value::Null);
    if on.get("node").is_some() {
        Place::Node(text(on, "node"))
    } else {
        Place::Member(text(on, "member"), number(on, "at"))
    }
}

fn part(value: &Value) -> Option<Part> {
    let id = text(value, "id");
    Some(match value.get("kind")?.as_str()? {
        "member" => Part::Member(Member {
            id,
            a: text(value, "a"),
            b: text(value, "b"),
            bar: flag(value, "bar"),
            release: value
                .get("release")
                .and_then(Value::as_array)
                .map(|r| [truthy(r.first()), truthy(r.get(1))]),
            ei: opt_number(value, "EI"),
            ea: opt_number(value, "EA"),
            bend: value.get("bend").filter(|b| b.is_object()).map(|b| Bend {
                sag: b.get("sag").and_then(Value::as_f64).unwrap_or(f64::NAN),
                sbend: b.get("shape").and_then(Value::as_str) == Some("sbend"),
                ghost: flag(b, "ghost"),
                label: opt_text(b, "label"),
            }),
            look: look(value),
        }),
        "support" => Part::Support(Support {
            id,
            node: text(value, "node"),
            kind: text(value, "type"),
            angle: number(value, "angle"),
            k: opt_number(value, "k"),
            settle: opt_number(value, "settle"),
            look: look(value),
        }),
        "force" => Part::Force(Force {
            id,
            on: place(value),
            value: number(value, "value"),
            angle: number(value, "angle"),
            perp: flag(value, "perp"),
            label: label(value),
            look: look(value),
        }),
        "moment" => Part::Moment(Moment {
            id,
            on: place(value),
            value: number(value, "value"),
            cw: flag(value, "cw"),
            label: label(value),
            look: look(value),
        }),
        "dist" => Part::Dist(Dist {
            id,
            member: text(value, "member"),
            from: dist_end(value, false).0,
            to: dist_end(value, true).0,
            w1: dist_end(value, false).1,
            w2: dist_end(value, true).1,
            angle: number(value, "angle"),
            perp: flag(value, "perp"),
            projected: flag(value, "projected"),
            label: label(value),
            look: look(value),
        }),
        "dim" => Part::Dim(Dimension {
            id,
            a: text(value, "a"),
            b: text(value, "b"),
            dir: text(value, "dir"),
            offset: number(value, "offset"),
            label: label(value),
            look: look(value),
        }),
        "label" => Part::Note(Note {
            id,
            at: P::of(value.get("at").unwrap_or(&Value::Null)),
            text: text(value, "text"),
            look: look(value),
        }),
        "angle" => Part::Angle(AngleArc {
            id,
            node: text(value, "node"),
            from: number(value, "from"),
            to: number(value, "to"),
            label: label(value),
            look: look(value),
        }),
        "axes" => Part::Axes {
            id,
            at: P::of(value.get("at").unwrap_or(&Value::Null)),
        },
        "cut" => Part::Cut(Cut {
            id,
            p: P::of(value.get("p").unwrap_or(&Value::Null)),
            q: P::of(value.get("q").unwrap_or(&Value::Null)),
            flip: flag(value, "flip"),
        }),
        _ => return None,
    })
}

/// A member's ends, unit vector a→b, its left-hand normal and its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub a: P,
    pub b: P,
    pub u: P,
    pub n: P,
    pub length: f64,
}

impl Model {
    /// 2.8's `asStructure`: the model when it has nodes and parts, else an empty one.
    pub fn read(model: &Value) -> Self {
        let (Some(nodes), Some(parts)) = (
            model.get("nodes").and_then(Value::as_array),
            model.get("parts").and_then(Value::as_array),
        ) else {
            return Self::default();
        };
        Self {
            nodes: nodes
                .iter()
                .map(|n| SNode {
                    id: text(n, "id"),
                    at: P::of(n),
                    name: opt_text(n, "name").filter(|name| !name.is_empty()),
                    hinge: flag(n, "hinge"),
                    shear: flag(n, "shear"),
                })
                .collect(),
            parts: parts.iter().filter_map(part).collect(),
        }
    }

    pub fn node(&self, id: &str) -> Option<&SNode> {
        self.nodes.iter().rev().find(|n| n.id == id)
    }

    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.parts.iter().filter_map(|p| match p {
            Part::Member(m) => Some(m),
            _ => None,
        })
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members().find(|m| m.id == id)
    }

    pub fn supports(&self) -> impl Iterator<Item = &Support> {
        self.parts.iter().filter_map(|p| match p {
            Part::Support(s) => Some(s),
            _ => None,
        })
    }

    pub fn frame_of(&self, member: &Member) -> Frame {
        let end = |id: &str| self.node(id).map_or(P::default(), |n| n.at);
        let (a, b) = (end(&member.a), end(&member.b));
        let length = a.dist(b);
        let u = if length == 0. {
            P::new(1., 0.)
        } else {
            P::new((b.x - a.x) / length, (b.y - a.y) / length)
        };
        Frame {
            a,
            b,
            u,
            n: P::new(-u.y, u.x),
            length,
        }
    }

    /// Where a place is: on a bent member's curve, at its distance along the member's chord.
    pub fn place_at(&self, place: &Place) -> P {
        match place {
            Place::Node(id) => self
                .nodes
                .iter()
                .find(|n| n.id == *id)
                .map_or(P::default(), |n| n.at),
            Place::Member(id, at) => self.member(id).map_or(P::default(), |m| {
                self.point_along(m, *at, &self.frame_of(m))
            }),
        }
    }

    /// The point s along a member's chord, carried onto its curve when it's bent.
    #[allow(clippy::unused_self, reason = "asked of the model, as its frame is")]
    pub fn point_along(&self, member: &Member, s: f64, f: &Frame) -> P {
        let on = P::new(f.a.x + f.u.x * s, f.a.y + f.u.y * s);
        let Some(bend) = bend_of(member) else {
            return on;
        };
        let (h, side) = (bend_offset(Some(bend), s, f.length), bend_side(f));
        P::new(on.x + side.x * h, on.y + side.y * h)
    }

    /// A member's name from its nodes' letters (AB), or its number.
    pub fn member_name(&self, member: &Member) -> String {
        let name = |id: &str| self.node(id).and_then(|n| n.name.clone());
        if let (Some(a), Some(b)) = (name(&member.a), name(&member.b)) {
            format!("{a}{b}")
        } else {
            let ix = self.members().position(|m| std::ptr::eq(m, member));
            ix.map_or(0, |i| i + 1).to_string()
        }
    }

    /// The member a point lies on, strictly between its ends, and how far along: a straight one,
    /// as a bent one isn't split.
    pub fn member_at(&self, at: P, tolerance: f64) -> Option<(&Member, f64)> {
        self.members().find_map(|member| {
            if bend_of(member).is_some() {
                return None;
            }
            let f = self.frame_of(member);
            let s = (at.x - f.a.x) * f.u.x + (at.y - f.a.y) * f.u.y;
            let off = ((at.x - f.a.x) * f.n.x + (at.y - f.a.y) * f.n.y).abs();
            (off <= tolerance && s > tolerance && s < f.length - tolerance).then_some((member, s))
        })
    }

    /// The member a point is on or beside, and how far along.
    pub fn member_near(&self, at: P, tolerance: f64) -> Option<(&Member, f64)> {
        let mut best: Option<(&Member, f64, f64)> = None;
        for member in self.members() {
            let f = self.frame_of(member);
            let s = ((at.x - f.a.x) * f.u.x + (at.y - f.a.y) * f.u.y)
                .min(f.length)
                .max(0.);
            // 2.8's: to the curve at the point's place along the chord, not the nearest point on it
            let off = at.dist(self.point_along(member, s, &f));
            if off <= tolerance && best.is_none_or(|(_, _, least)| off < least) {
                best = Some((member, s, off));
            }
        }
        best.map(|(member, s, _)| (member, s))
    }
}

// ─── bent members ───

/// A member's own way along: left to right, or up when it's vertical.
pub(crate) fn forward(u: P) -> bool {
    u.x > 1e-9 || (u.x.abs() <= 1e-9 && u.y > 0.)
}

/// An S-bend's inner control points sit this many times its largest offset off the chord: 2√3.
fn s_bend() -> f64 {
    2. * 3f64.sqrt()
}

/// A member's bend when it has one that draws (a finite sag that isn't 0, on a beam).
pub(crate) fn bend_of(member: &Member) -> Option<&Bend> {
    member
        .bend
        .as_ref()
        .filter(|b| !member.bar && b.sag.is_finite() && b.sag != 0.)
}

/// The way a positive sag goes: the left-hand normal of the member taken left to right (or up).
pub(crate) fn bend_side(f: &Frame) -> P {
    if forward(f.u) {
        f.n
    } else {
        P::new(-f.n.x, -f.n.y)
    }
}

/// How far along the chord, as a fraction, the curve is furthest from it.
pub(crate) fn bend_peak(bend: &Bend) -> f64 {
    if bend.sbend {
        (3. - 3f64.sqrt()) / 6.
    } else {
        0.5
    }
}

/// The curve's offset from the chord, s along it.
pub(crate) fn bend_offset(bend: Option<&Bend>, s: f64, length: f64) -> f64 {
    let Some(bend) = bend.filter(|_| length != 0.) else {
        return 0.;
    };
    let t = s / length;
    if bend.sbend {
        3. * s_bend() * bend.sag * t * (1. - t) * (1. - 2. * t)
    } else {
        4. * bend.sag * t * (1. - t)
    }
}

/// A bent member's curve as one cubic Bézier from a to b: its two inner control points.
pub(crate) fn bend_controls(f: &Frame, bend: &Bend, sag: f64) -> [P; 2] {
    let k = if bend.sbend {
        s_bend() * sag
    } else {
        (4. / 3.) * sag
    };
    let side = bend_side(f);
    let at = |t: f64, h: f64| {
        P::new(
            f.a.x + (f.b.x - f.a.x) * t + side.x * h,
            f.a.y + (f.b.y - f.a.y) * t + side.y * h,
        )
    };
    [at(1. / 3., k), at(2. / 3., if bend.sbend { -k } else { k })]
}

/// What a distributed load's w is multiplied by to give it per length of member.
pub(crate) fn per_length(load: &Dist, u: P) -> f64 {
    if load.projected { u.x.abs() } else { 1. }
}

/// A load's direction as a unit vector (perpendicular loads need their member's frame).
pub(crate) fn load_direction(angle: f64, perp: bool, member_u: Option<P>) -> P {
    if let Some(u) = member_u.filter(|_| perp) {
        return P::new(u.y, -u.x);
    }
    let t = (angle * std::f64::consts::PI) / 180.;
    P::new(t.cos(), t.sin())
}

/// JavaScript's `Math.sign`: 0 for 0.
pub(crate) fn sign(v: f64) -> f64 {
    if v > 0. {
        1.
    } else if v < 0. {
        -1.
    } else {
        v
    }
}

// ─── units ───

/// A unit system's names (TeX) and the grid steps the canvas offers in its length unit.
#[derive(Debug, PartialEq)]
pub(crate) struct Units {
    pub id: &'static str,
    pub label: &'static str,
    pub force: &'static str,
    pub length: &'static str,
    pub grids: [f64; 4],
    /// Its force in kN and its length in m.
    pub si: (f64, f64),
    /// Centimetres of canvas one of its lengths takes at 100 %.
    pub canvas_cm: f64,
}

pub(crate) const UNITS: [Units; 4] = [
    Units {
        id: "kN-m",
        label: "kN and m",
        force: "kN",
        length: "m",
        grids: [0.1, 0.25, 0.5, 1.],
        si: (1., 1.),
        canvas_cm: 1.5,
    },
    Units {
        id: "N-mm",
        label: "N and mm",
        force: "N",
        length: "mm",
        grids: [100., 250., 500., 1000.],
        si: (1e-3, 1e-3),
        canvas_cm: 0.0015,
    },
    Units {
        id: "kip-ft",
        label: "kip and ft",
        force: "kip",
        length: "ft",
        grids: [0.5, 1., 2., 5.],
        si: (4.448_221_615_260_5, 0.3048),
        canvas_cm: 0.45,
    },
    Units {
        id: "lb-in",
        label: "lb and in",
        force: "lb",
        length: "in",
        grids: [6., 12., 24., 60.],
        si: (4.448_221_615_260_5e-3, 0.0254),
        canvas_cm: 0.04,
    },
];

pub(crate) fn units(id: &str) -> &'static Units {
    UNITS.iter().find(|u| u.id == id).unwrap_or(&UNITS[0])
}

// ─── the file ───

/// The drawing has what Spectrum 2.5 added (a shear release, a settlement, a load on plan, the
/// deflected shape, x labels) or later (a part's colour or thickness, a bent member): version 5.
pub(crate) fn needs_version5(raw: &Value, style: &Map<String, Value>) -> bool {
    let model = Model::read(raw);
    let has = |value: &Value, key: &str| value.get(key).is_some();
    let parts = raw
        .get("parts")
        .and_then(Value::as_array)
        .filter(|_| raw.get("nodes").is_some_and(Value::is_array));
    style.contains_key("deflection")
        || style.contains_key("positions")
        || model.nodes.iter().any(|n| n.shear)
        || model.members().any(|m| bend_of(m).is_some())
        || parts.is_some_and(|parts| {
            parts.iter().any(|p| {
                let kind = p.get("kind").and_then(Value::as_str);
                (kind == Some("support") && has(p, "settle"))
                    || (kind == Some("dist") && has(p, "projected"))
                    || has(p, "colour")
                    || has(p, "width")
            })
        })
}

/// What a drawing's deflections are worth: they hang on EI, which starts as nothing entered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Deflections {
    /// Every beam has its EI: lengths.
    True,
    /// None has one: multiples of 1/EI.
    PerEi,
    /// Neither: some have one, or a spring or a settlement is measured against an EI of 1.
    Unknown,
}

impl Model {
    pub fn deflections(&self) -> Deflections {
        let entered = |m: &&Member| m.ei.is_some_and(|ei| ei > 0.);
        let beams: Vec<&Member> = self.members().filter(|m| !m.bar && m.a != m.b).collect();
        let given = |s: &Support| {
            matches!(s.kind.as_str(), "spring" | "rotspring") || s.settle.is_some_and(|v| v != 0.)
        };
        if beams.iter().all(entered) {
            Deflections::True
        } else if beams.iter().any(entered) || self.supports().any(given) {
            Deflections::Unknown
        } else {
            Deflections::PerEi
        }
    }
}

/// 2.8's empty structure.
pub(crate) fn empty() -> Value {
    serde_json::json!({ "nodes": [], "parts": [] })
}
