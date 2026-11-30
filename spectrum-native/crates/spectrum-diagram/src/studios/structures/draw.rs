//! What a structure drawing shows in each view (2.8's `structures/draw.ts`), as a list of lines,
//! arcs, symbols and labels in centimetres. The code writes it as TikZ (`code.rs`) and the canvas
//! draws the same list (`canvas.rs`), so what is on the canvas is what the PDF will show.

mod diagrams;
mod parts;
mod sections;

use super::looks::{DiagramLooks, read_looks};
use super::model::{Frame, Member, Model, Part, UNITS, Units, units};
use super::solve::Solution;
use super::symbols::SUPPORT_DEPTH;
use crate::format::js_round;
use crate::studios::kit::labels::{
    Anchor, Label, LabelBox, ShapeItem, overlap, place_labels, shapes_of, text_box,
};
use crate::studios::kit::{
    P, Thickness, as_thickness, cubic_points, format_value, is_colour, js_hypot,
};
use crate::units::UnitWriter;
use serde_json::{Map, Value};
use std::cell::RefCell;

// ─── style ───

/// The views, as the file names them and as the picture's heading says.
pub(crate) const VIEWS: [(&str, &str); 6] = [
    ("loading", "Loading diagram"),
    ("fbd", "Free-body diagram"),
    (
        "diagrams",
        "Free-body diagram with shear and bending moment diagrams",
    ),
    ("forces", "Member forces"),
    ("joint", "Joint free-body diagram"),
    ("section", "Section free-body diagram"),
];

/// The deflected shape drawn with the diagrams: fitted to them, or the true deflections times this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Deflection {
    Fit,
    Times(f64),
}

#[derive(Clone, Debug, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "2.8's style, a switch for each"
)]
pub(crate) struct StructStyle {
    pub view: &'static str,
    /// Bending moments on the tension side (sagging below) rather than positive up.
    pub tension: bool,
    pub units: &'static Units,
    /// Significant figures in the values.
    pub figures: usize,
    pub si_units: bool,
    pub physics: bool,
    /// Node letters shown.
    pub names: bool,
    /// The structure's larger side, in cm.
    pub width: f64,
    /// The canvas grid, an index into the unit's steps.
    pub grid: usize,
    pub diagrams: DiagramLooks,
    /// The joint or cut the joint and section views show.
    pub joint: Option<String>,
    pub cut: Option<String>,
    pub deflection: Option<Deflection>,
    /// The diagrams mark x where the shear is zero.
    pub positions: bool,
}

/// The style kept in the file, anything unknown replaced by its default.
pub(crate) fn read_style(raw: &Map<String, Value>) -> StructStyle {
    let n = |key: &str, min: f64, max: f64, fallback: f64| {
        raw.get(key)
            .and_then(Value::as_f64)
            .filter(|v| *v >= min && *v <= max)
            .unwrap_or(fallback)
    };
    let word = |key: &str| raw.get(key).and_then(Value::as_str).unwrap_or_default();
    let on = |key: &str| raw.get(key) == Some(&Value::Bool(true));
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "2 to 5 and 0 to 3"
    )]
    let whole = |v: f64| js_round(v) as usize;
    StructStyle {
        view: VIEWS
            .iter()
            .find(|(v, _)| *v == word("view"))
            .map_or("diagrams", |(v, _)| v),
        tension: word("moments") != "positive",
        units: UNITS
            .iter()
            .find(|u| u.id == word("units"))
            .unwrap_or_else(|| units("kN-m")),
        figures: whole(n("figures", 2., 5., 3.)),
        si_units: on("siUnits"),
        physics: on("physics"),
        names: raw.get("names") != Some(&Value::Bool(false)),
        width: n("width", 3., 20., 8.),
        grid: whole(n("grid", 0., 3., 1.)),
        diagrams: read_looks(raw.get("diagrams")),
        joint: raw.get("joint").and_then(Value::as_str).map(str::to_owned),
        cut: raw.get("cut").and_then(Value::as_str).map(str::to_owned),
        deflection: match raw.get("deflection") {
            Some(Value::String(fit)) if fit == "fit" => Some(Deflection::Fit),
            Some(Value::Number(times)) => times
                .as_f64()
                .filter(|t| *t >= 1e-12)
                .map(Deflection::Times),
            _ => None,
        },
        positions: on("positions"),
    }
}

// ─── the display list ───

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ink {
    Member,
    Bar,
    Zero,
    Line,
    Load,
    Reaction,
    Force,
    Dimension,
    Cut,
    Faint,
    Axis,
    Chord,
}

impl Ink {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Bar => "bar",
            Self::Zero => "zero",
            Self::Line => "line",
            Self::Load => "load",
            Self::Reaction => "reaction",
            Self::Force => "force",
            Self::Dimension => "dimension",
            Self::Cut => "cut",
            Self::Faint => "faint",
            Self::Axis => "axis",
            Self::Chord => "chord",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Fill {
    Shear,
    Moment,
    Axial,
    Load,
}

impl Fill {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shear => "shear",
            Self::Moment => "moment",
            Self::Axial => "axial",
            Self::Load => "load",
        }
    }
}

/// A part's own colour and thickness on what it draws (the code writes them after the ink's).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Own {
    pub colour: Option<String>,
    pub width: Option<Thickness>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    /// A polyline, or with `controls` a cubic Bézier from its first point to its second.
    Line {
        pts: Vec<P>,
        ink: Ink,
        closed: bool,
        fill: Option<Fill>,
        /// `->` or `<->`.
        arrow: Option<&'static str>,
        id: Option<String>,
        controls: Option<[P; 2]>,
        own: Own,
    },
    /// An arc with an arrowhead at its `to` end; angles in degrees.
    Arc {
        c: P,
        r: f64,
        from: f64,
        to: f64,
        ink: Ink,
        id: Option<String>,
        own: Own,
    },
    Pic {
        name: String,
        at: P,
        rotate: f64,
        id: Option<String>,
        faint: bool,
        colour: Option<String>,
    },
    /// A label; one with `around` may move around that point to keep clear of the drawing.
    Text {
        label: Label,
        id: Option<String>,
        colour: Option<String>,
    },
    Dot {
        at: P,
        r: f64,
        open: bool,
    },
}

impl Item {
    fn line(pts: Vec<P>, ink: Ink) -> Self {
        Self::Line {
            pts,
            ink,
            closed: false,
            fill: None,
            arrow: None,
            id: None,
            controls: None,
            own: Own::default(),
        }
    }

    fn arrow(pts: Vec<P>, ink: Ink, id: Option<&str>, own: Own) -> Self {
        Self::Line {
            pts,
            ink,
            closed: false,
            fill: None,
            arrow: Some("->"),
            id: id.map(str::to_owned),
            controls: None,
            own,
        }
    }

    fn text(at: P, tex: impl Into<String>, anchor: Anchor) -> Self {
        Self::Text {
            label: Label {
                at,
                tex: tex.into(),
                anchor,
                around: None,
                optional: false,
            },
            id: None,
            colour: None,
        }
    }

    /// A label that may move around the point it labels.
    fn label(at: P, tex: impl Into<String>, d: P, around: P, id: Option<&str>) -> Self {
        Self::Text {
            label: Label {
                at,
                tex: tex.into(),
                anchor: anchor_for(d),
                around: Some(around),
                optional: false,
            },
            id: id.map(str::to_owned),
            colour: None,
        }
    }

    fn coloured(mut self, own: &Own) -> Self {
        if let Self::Text { colour, .. } = &mut self {
            colour.clone_from(&own.colour);
        }
        self
    }

    fn with_id(mut self, new: &str) -> Self {
        match &mut self {
            Self::Line { id, .. }
            | Self::Arc { id, .. }
            | Self::Pic { id, .. }
            | Self::Text { id, .. } => *id = Some(new.to_owned()),
            Self::Dot { .. } => {}
        }
        self
    }

    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Line { id, .. }
            | Self::Arc { id, .. }
            | Self::Pic { id, .. }
            | Self::Text { id, .. } => id.as_deref(),
            Self::Dot { .. } => None,
        }
    }
}

pub(crate) use crate::studios::kit::labels::anchor_for;

/// A part's colour and thickness for its lines, or its colour alone for its text and symbols: only
/// what the code can write.
pub(crate) fn own(look: &super::model::Look, lines: bool) -> Own {
    Own {
        colour: look
            .colour
            .as_ref()
            .filter(|c| !c.is_empty() && is_colour(c))
            .cloned(),
        width: if lines {
            as_thickness(look.width.as_ref())
        } else {
            None
        },
    }
}

/// A part of the picture: a comment heads it in the export, and a shift puts it in a scope.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Block {
    pub title: String,
    pub items: Vec<Item>,
    pub shift: Option<P>,
}

impl Block {
    fn new(title: &str, items: Vec<Item>) -> Self {
        Self {
            title: title.to_owned(),
            items,
            shift: None,
        }
    }

    pub fn shift(&self) -> P {
        self.shift.unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Scene {
    pub blocks: Vec<Block>,
    /// Why a joint or section view couldn't be drawn, or a warning about it.
    pub message: Option<String>,
    /// Centimetres a drawing unit.
    pub scale: f64,
    /// Its text uses siunitx's `\qty`, `\unit` or `\num`.
    pub siunitx: bool,
}

// ─── helpers ───

fn unit(p: P) -> P {
    let l = js_hypot(p.x, p.y);
    if l == 0. || l.is_nan() {
        P::default()
    } else {
        P::new(p.x / l, p.y / l)
    }
}

/// Centimetres a drawing unit for the export: the larger side of the nodes fills the style's width.
pub(crate) fn fit_scale(model: &Model, width: f64) -> f64 {
    if model.nodes.is_empty() {
        return 1.;
    }
    let range = |of: fn(&P) -> f64| {
        let values = model.nodes.iter().map(|n| of(&n.at));
        values.clone().fold(f64::NEG_INFINITY, f64::max) - values.fold(f64::INFINITY, f64::min)
    };
    let span = range(|p| p.x).max(range(|p| p.y));
    if span > 0. { width / span } else { 1. }
}

/// The extent of some items in centimetres, with room for labels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Extent {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

pub(crate) fn extent_of<'a>(items: impl IntoIterator<Item = &'a Item>) -> Extent {
    let mut e = Extent {
        min_x: f64::INFINITY,
        max_x: f64::NEG_INFINITY,
        min_y: f64::INFINITY,
        max_y: f64::NEG_INFINITY,
    };
    let mut take = |p: P, pad: f64| {
        e.min_x = e.min_x.min(p.x - pad);
        e.max_x = e.max_x.max(p.x + pad);
        e.min_y = e.min_y.min(p.y - pad);
        e.max_y = e.max_y.max(p.y + pad);
    };
    for item in items {
        match item {
            Item::Line { pts, controls, .. } => match controls {
                Some([c1, c2]) if pts.len() >= 2 => {
                    for p in cubic_points(pts[0], *c1, *c2, pts[1], 24) {
                        take(p, 0.);
                    }
                }
                _ => pts.iter().for_each(|p| take(*p, 0.)),
            },
            Item::Arc { c, r, .. } => take(*c, *r),
            Item::Pic { at, .. } => take(*at, SUPPORT_DEPTH),
            Item::Dot { at, r, .. } => take(*at, *r),
            Item::Text { label, .. } => take(label.at, 0.35),
        }
    }
    if e.min_x > e.max_x {
        Extent::default()
    } else {
        e
    }
}

fn box_of(item: &Item) -> Option<LabelBox> {
    match item {
        Item::Text { label, .. } => Some(text_box(label)),
        _ => None,
    }
}

/// Labels that would overlap one before them moved down until they don't (a few steps at most):
/// for forces, which all matter.
fn nudge(items: Vec<Item>) -> Vec<Item> {
    let mut boxes: Vec<LabelBox> = Vec::new();
    items
        .into_iter()
        .map(|mut item| {
            if let Item::Text { label, .. } = &mut item {
                for _ in 0..4 {
                    if !boxes.iter().any(|b| overlap(text_box(label), *b)) {
                        break;
                    }
                    label.at = P::new(label.at.x, label.at.y - 0.32);
                }
                boxes.push(text_box(label));
            }
            item
        })
        .collect()
}

/// Labels whose boxes would overlap one kept before them are left out.
fn declutter(items: Vec<Item>) -> Vec<Item> {
    let mut boxes: Vec<LabelBox> = Vec::new();
    items
        .into_iter()
        .filter(|item| {
            let Some(b) = box_of(item) else { return true };
            if boxes.iter().any(|kept| overlap(b, *kept)) {
                return false;
            }
            boxes.push(b);
            true
        })
        .collect()
}

const LOAD: f64 = 0.9;
const GAP: f64 = 0.06;

/// N, V or M along a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comp {
    N,
    V,
    M,
}

/// What of a load a view keeps: nothing, all of it, or what lies between two places along its member.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Keep {
    No,
    All,
    Range(f64, f64),
}

/// Everything `buildScene`'s closures shared.
struct Builder<'a> {
    model: &'a Model,
    solution: &'a Solution,
    style: &'a StructStyle,
    canvas: bool,
    scale: f64,
    /// The members that draw: both joints there, and some length.
    all: Vec<&'a Member>,
    si: RefCell<UnitWriter>,
    solved: bool,
    w_max: f64,
}

impl<'a> Builder<'a> {
    fn p(&self, p: P) -> P {
        P::new(p.x * self.scale, p.y * self.scale)
    }

    fn fmt(&self, v: f64) -> String {
        format_value(v, self.style.figures)
    }

    fn value(&self, v: f64, unit: &str) -> String {
        self.si.borrow_mut().qty(&self.fmt(v), unit)
    }

    fn equals(&self, maths: &str, v: f64, unit: &str) -> String {
        self.si.borrow_mut().equals(maths, &self.fmt(v), unit)
    }

    fn force_unit(&self) -> &'static str {
        self.style.units.force
    }

    fn length_unit(&self) -> &'static str {
        self.style.units.length
    }

    fn moment_unit(&self) -> String {
        format!("{}\\,{}", self.force_unit(), self.length_unit())
    }

    fn at_node(&self, id: &str) -> P {
        self.p(self.model.node(id).map_or(P::default(), |n| n.at))
    }

    fn name_of(&self, id: &str) -> Option<&str> {
        self.model.node(id).and_then(|n| n.name.as_deref())
    }

    fn frame(&self, m: &Member) -> Frame {
        self.model.frame_of(m)
    }

    /// A point s along a member's chord, in cm.
    fn along(&self, f: &Frame, s: f64) -> P {
        self.p(f.a.plus(f.u.times(s)))
    }

    fn member_of(&self, id: &str) -> Option<&'a Member> {
        self.all.iter().find(|m| m.id == id).copied()
    }

    // ─── the whole structure, as most views draw it ───

    fn whole(&self, fbd: bool) -> Vec<Block> {
        let everything = |_: &str| true;
        let mut structure = self.member_items(&|_| Some((0., f64::INFINITY)), None);
        structure.extend(self.name_items(&everything));
        let supports = if fbd {
            if self.canvas {
                self.support_items(&everything, true)
            } else {
                Vec::new()
            }
        } else {
            self.support_items(&everything, false)
        };
        let mut loads = self.load_items(&|_| Keep::All);
        loads.extend(self.settle_items(&everything));
        let mut blocks = vec![
            Block::new("Structure", structure),
            Block::new("Supports", supports),
            Block::new("Loads", loads),
            Block::new(
                "Reactions",
                if fbd {
                    self.reaction_items(&everything)
                } else {
                    Vec::new()
                },
            ),
        ];
        // dimensions below the structure go under its supports and reactions
        let floor = extent_of(blocks.iter().flat_map(|b| &b.items)).min_y - 0.3;
        blocks.push(Block::new(
            "Dimensions and labels",
            self.note_items(true, floor),
        ));
        blocks
    }

    fn scene(&self, blocks: Vec<Block>, message: Option<String>) -> Scene {
        let mut blocks = clear_labels(blocks);
        blocks.retain(|b| !b.items.is_empty());
        Scene {
            blocks,
            message,
            scale: self.scale,
            siunitx: self.si.borrow().used,
        }
    }

    fn build(&self) -> Scene {
        let style = self.style;
        let view = if self.canvas && matches!(style.view, "joint" | "section") {
            "fbd"
        } else {
            style.view
        };
        match view {
            "loading" => self.scene(self.whole(false), None),
            "fbd" => {
                let mut blocks = self.whole(true);
                if let Some(joint) = style.joint.as_deref().filter(|j| {
                    self.canvas && style.view == "joint" && self.model.node(j).is_some()
                }) {
                    blocks.push(Block::new(
                        "Joint",
                        vec![Item::Dot {
                            at: self.at_node(joint),
                            r: 0.3,
                            open: true,
                        }],
                    ));
                }
                self.scene(blocks, None)
            }
            "diagrams" => {
                let mut blocks = self.whole(true);
                if self.solved {
                    let flat: Vec<Item> = blocks.iter().flat_map(|b| b.items.clone()).collect();
                    blocks.extend(if self.is_beam() {
                        self.beam_diagrams(&flat)
                    } else {
                        self.frame_diagrams(&flat)
                    });
                }
                self.scene(blocks, None)
            }
            "forces" => {
                let zero: Vec<&str> = if self.solved {
                    self.all
                        .iter()
                        .filter(|m| self.zero_force(m))
                        .map(|m| m.id.as_str())
                        .collect()
                } else {
                    Vec::new()
                };
                let mut blocks = self.whole(true);
                let mut structure = self.member_items(&|_| Some((0., f64::INFINITY)), Some(&zero));
                structure.extend(self.name_items(&|_| true));
                blocks[0] = Block::new("Structure", structure);
                blocks.push(Block::new(
                    "Member forces",
                    if self.solved {
                        self.member_force_items()
                    } else {
                        Vec::new()
                    },
                ));
                self.scene(blocks, None)
            }
            "joint" => self.joint_scene(),
            _ => self.section_scene(),
        }
    }
}

/// The scene in centimetres. The canvas passes `canvas`, which draws a free-body diagram's
/// supports faint and shows the joint and section views as the whole structure.
pub(crate) fn build_scene(
    model: &Model,
    solution: &Solution,
    style: &StructStyle,
    canvas: bool,
) -> Scene {
    let all: Vec<&Member> = model
        .members()
        .filter(|m| {
            model.node(&m.a).is_some()
                && model.node(&m.b).is_some()
                && model.frame_of(m).length > 0.
        })
        .collect();
    let w_max = model
        .parts
        .iter()
        .filter_map(|p| match p {
            Part::Dist(d) => Some(d.w1.abs().max(d.w2.abs())),
            _ => None,
        })
        .fold(1e-12, f64::max);
    Builder {
        model,
        solution,
        style,
        canvas,
        scale: fit_scale(model, style.width),
        all,
        si: RefCell::new(UnitWriter::new(style.si_units, style.physics)),
        solved: solution.status.is_ok(),
        w_max,
    }
    .build()
}

// ─── labels clear of the drawing ───

fn shape_item(item: &Item) -> Option<ShapeItem> {
    Some(match item {
        Item::Line {
            pts,
            closed,
            fill,
            controls,
            ..
        } => ShapeItem::Line {
            pts: pts.clone(),
            closed: *closed,
            fill: fill.is_some(),
            controls: controls.map(|[a, b]| (a, b)),
        },
        Item::Arc { c, r, from, to, .. } => ShapeItem::Arc {
            c: *c,
            r: *r,
            from: *from,
            to: *to,
        },
        Item::Pic {
            name, at, rotate, ..
        } => ShapeItem::Pic {
            name: name.clone(),
            at: *at,
            rotate: *rotate,
        },
        Item::Dot { at, r, .. } => ShapeItem::Dot { at: *at, r: *r },
        Item::Text { .. } => return None,
    })
}

/// A scene's labels moved off its members, arrows, supports and diagram outlines. The last
/// block's are placed first and the structure's own (the node letters) last, so the values sit by
/// what they belong to and a letter goes where there's room.
pub(crate) fn clear_labels(mut blocks: Vec<Block>) -> Vec<Block> {
    let shape_items: Vec<(ShapeItem, P)> = blocks
        .iter()
        .flat_map(|b| {
            b.items
                .iter()
                .filter_map(|i| Some((shape_item(i)?, b.shift())))
        })
        .collect();
    let shapes = shapes_of(shape_items.iter().map(|(item, shift)| (item, *shift)));
    let mut keys: Vec<(usize, usize)> = Vec::new();
    let mut labels: Vec<(Label, P)> = Vec::new();
    for (i, b) in blocks.iter().enumerate().rev() {
        for (j, item) in b.items.iter().enumerate() {
            if let Item::Text { label, .. } = item {
                keys.push((i, j));
                labels.push((label.clone(), b.shift()));
            }
        }
    }
    let placed = place_labels(&labels, &shapes);
    let mut gone: Vec<(usize, usize)> = Vec::new();
    for ((i, j), placed) in keys.into_iter().zip(placed) {
        match (placed, &mut blocks[i].items[j]) {
            (Some(moved), Item::Text { label, .. }) => *label = moved,
            _ => gone.push((i, j)),
        }
    }
    for (i, block) in blocks.iter_mut().enumerate() {
        let mut j = 0;
        block.items.retain(|_| {
            j += 1;
            !gone.contains(&(i, j - 1))
        });
    }
    blocks
}
