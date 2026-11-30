//! What the presets share (2.8's `form/fluids.ts`): the fluids with their relative densities and
//! fills (a tint as the lecture slides shade them, or the exam papers' black and white), the ▽
//! free-surface mark, hatched walls and ground, dimension lines, and a picture being written whose
//! labels are placed clear of what it draws.

use super::presets::{Drawn, FormField, Shown, Values};
use crate::format::DiagramCode;
use crate::studios::kit::labels::{Label, ShapeItem, anchor_for, place_labels, shapes_of};
use crate::studios::kit::{P, at, escape_tex, format_value, js_space, num};
use crate::units::UnitWriter;
use regex::{NoExpand, Regex};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

pub(crate) type Pattern = LazyLock<Option<Regex>>;

/// `text.replace(/pattern/g, with)`, `with` taken literally.
pub(crate) fn replace_all(pattern: &Pattern, text: &str, with: &str) -> String {
    match pattern.as_ref() {
        Some(re) => re.replace_all(text, NoExpand(with)).into_owned(),
        None => text.to_owned(),
    }
}

/// JavaScript's `trim`.
pub(crate) fn js_trim(text: &str) -> &str {
    text.trim_matches(js_space)
}

/// JavaScript's `a || b` for numbers: `b` when `a` is 0 or not a number.
pub(crate) fn or(a: f64, b: f64) -> f64 {
    if a == 0. || a.is_nan() { b } else { a }
}

/// JavaScript's `Math.sign`.
pub(crate) fn sign(v: f64) -> f64 {
    if v > 0. {
        1.
    } else if v < 0. {
        -1.
    } else {
        v
    }
}

/// `Math.min(...values)` and `Math.max(...values)`: ±∞ for none.
pub(crate) fn min_of(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(f64::INFINITY, f64::min)
}

pub(crate) fn max_of(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(f64::NEG_INFINITY, f64::max)
}

/// The drawing's unit writer, shared by the closures that write a picture.
pub(crate) struct Si(RefCell<UnitWriter>);

impl Si {
    pub fn new(style: &Map<String, Value>) -> Self {
        let on = |key: &str| style.get(key) == Some(&Value::Bool(true));
        Self(RefCell::new(UnitWriter::new(on("siUnits"), on("physics"))))
    }

    pub fn qty(&self, value: &str, unit: &str) -> String {
        self.0.borrow_mut().qty(value, unit)
    }

    pub fn equals(&self, maths: &str, value: &str, unit: &str) -> String {
        self.0.borrow_mut().equals(maths, value, unit)
    }

    pub fn unit(&self, unit: &str) -> String {
        self.0.borrow_mut().unit(unit)
    }

    pub fn used(&self) -> bool {
        self.0.borrow().used
    }
}

// ─── fluids ───

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exam {
    Dashes,
    Dots,
    Hatch,
    None,
}

/// A fluid a preset's fields name. `tint`: a region's fill on the slides; `tube`: the stronger
/// colour a thin tube shows; `grey`: a tube on an exam paper.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fluid {
    pub id: &'static str,
    pub name: &'static str,
    pub rd: f64,
    /// kg/m³
    pub rho: f64,
    pub tint: &'static str,
    pub tube: &'static str,
    pub grey: &'static str,
    pub exam: Exam,
    /// "Oil, RD = 0.83"
    pub label: String,
}

type FluidRow = (
    &'static str,
    &'static str,
    f64,
    &'static str,
    &'static str,
    &'static str,
    Exam,
);
const FLUIDS: [FluidRow; 6] = [
    (
        "water",
        "Water",
        1.,
        "cyan!15",
        "cyan!45",
        "black!8",
        Exam::Dashes,
    ),
    (
        "seawater",
        "Seawater",
        1.025,
        "teal!25",
        "teal!50",
        "black!16",
        Exam::Dashes,
    ),
    (
        "oil",
        "Oil",
        0.85,
        "orange!35",
        "orange!70",
        "black!25",
        Exam::Dots,
    ),
    (
        "glycerin",
        "Glycerin",
        1.26,
        "cyan!45",
        "blue!45",
        "black!40",
        Exam::Dots,
    ),
    (
        "mercury",
        "Mercury",
        13.6,
        "black!45",
        "black!55",
        "black!85",
        Exam::Hatch,
    ),
    ("air", "Air", 0., "white", "white", "white", Exam::None),
];

/// g, 9.81 m/s² as the course takes it.
pub(crate) const G: f64 = 9.81;

/// A fluid by its id (water for one that isn't a fluid) with the relative density typed; 0 or
/// less takes the fluid's usual one.
pub(crate) fn fluid(id: &str, typed: f64) -> Fluid {
    let (id, name, usual, tint, tube, grey, exam) = FLUIDS
        .iter()
        .find(|f| f.0 == id)
        .copied()
        .unwrap_or(FLUIDS[0]);
    let rd = if typed > 0. { typed } else { usual };
    let label = if rd == 0. {
        name.to_owned()
    } else {
        format!("{name}, RD = {}", fmt(rd))
    };
    Fluid {
        id,
        name,
        rd,
        rho: rd * 1000.,
        tint,
        tube,
        grey,
        exam,
        label,
    }
}

/// The fluid a preset's fields name, with its density and its label.
pub(crate) fn fluid_of(values: &Values, key: &str) -> Fluid {
    fluid(&values.text(key), values.num(&format!("{key}RD")))
}

/// A fluid's two fields: which fluid, and its relative density (0 takes the fluid's usual one).
pub(crate) fn fluid_fields(
    key: &str,
    label: &str,
    shown: Option<Shown>,
    none: bool,
) -> Vec<FormField> {
    let mut options: Vec<(&str, &str)> = if none {
        vec![("none", "None")]
    } else {
        Vec::new()
    };
    options.extend(FLUIDS.iter().map(|f| (f.0, f.1)));
    let mut which = FormField::choice(key, label, &options);
    which.shown.clone_from(&shown);
    let fluid_key = key.to_owned();
    let density = FormField::number(&format!("{key}RD"), "Relative density", "", 0., 30.)
        .shown(move |v| shown.as_ref().is_none_or(|shown| shown(v)) && !v.is(&fluid_key, "none"));
    vec![which, density]
}

pub(crate) fn look_field() -> FormField {
    FormField::choice(
        "look",
        "Look",
        &[
            ("colour", "Lecture slides (tinted)"),
            ("exam", "Exam paper (black and white)"),
        ],
    )
}

pub(crate) fn results_field() -> FormField {
    FormField::switch("results", "Write the results under the figure")
}

// ─── names a figure draws, which the user can change (in a Names fold) ───

/// A name field: TeX maths without the dollar signs, in the Names fold; empty hides that label.
pub(crate) fn name_field(key: &str, label: &str) -> FormField {
    FormField::text(key, label).grouped("Names")
}

/// A name as typed, ready to go between dollar signs: its % escaped as the form's other text is,
/// and no $ of its own.
pub(crate) fn name_of(values: &Values, key: &str) -> String {
    let typed = match values.0.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(_) => values.text(key),
    };
    escape_tex(&js_trim(&typed).replace('$', ""), "%")
}

/// A name and what follows it as one maths label, or nothing when the name is empty.
pub(crate) fn named(name: &str) -> String {
    if name.is_empty() {
        String::new()
    } else {
        format!("${name}$")
    }
}

/// n to some significant figures as 2.8's `formatValue` writes it, what isn't a number as
/// JavaScript names it.
pub(crate) fn fmt_to(n: f64, figures: usize) -> String {
    if n.is_infinite() {
        return if n > 0. { "Infinity" } else { "-Infinity" }.into();
    }
    format_value(n, figures)
}

/// n to four significant figures, as the course's worked answers give them.
pub(crate) fn fmt(n: f64) -> String {
    fmt_to(n, 4)
}

/// A pressure in Pa written in kPa from 10 kPa up, in Pa below: (value, unit).
pub(crate) fn pressure(pa: f64) -> (String, &'static str) {
    if pa.abs() >= 1e4 {
        (fmt(pa / 1000.), "kPa")
    } else {
        (fmt(pa), "Pa")
    }
}

/// The labels' text as the spacing measures it: a Greek letter one letter wide, `\mathrm`,
/// `\mathbf` and `\text` not at all.
fn measured(tex: &str) -> String {
    static FONTS: Pattern = LazyLock::new(|| Regex::new(r"\\(?:mathrm|mathbf|text)(?-u:\b)").ok());
    static LETTERS: Pattern =
        LazyLock::new(|| Regex::new(r"\\(?:theta|rho|Delta|max|lambda)(?-u:\b)").ok());
    static CIRC: Pattern = LazyLock::new(|| Regex::new(r"\\circ(?-u:\b)").ok());
    let text = replace_all(&FONTS, tex, "");
    let text = replace_all(&LETTERS, &text, "x");
    replace_all(&CIRC, &text, "")
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    Text(String),
    /// A label's node, written where the label is placed once all are.
    Label(usize),
}

/// What [`Sc::finish`] gives: the picture's lines, whether its fills need the patterns library,
/// the labels as placed and the shapes.
pub(crate) struct Finished {
    pub body: Vec<String>,
    pub patterns: bool,
    pub labels: Vec<Label>,
    pub shapes: Vec<crate::studios::kit::labels::Shape>,
}

/// A drawing being written: its lines, the shapes its labels keep clear of, and its labels, each
/// written where its marker is once all are placed (in the order they were added, fixed ones
/// staying where they are).
pub(crate) struct Sc {
    look: String,
    pub lines: Vec<Line>,
    pub items: Vec<ShapeItem>,
    labels: Vec<Label>,
    /// A label's colour, when it isn't the picture's.
    colours: HashMap<usize, String>,
    patterns: bool,
}

impl Sc {
    pub fn new(look: &str) -> Self {
        Self {
            look: look.to_owned(),
            lines: Vec::new(),
            items: Vec::new(),
            labels: Vec::new(),
            colours: HashMap::new(),
            patterns: false,
        }
    }

    pub fn add(&mut self, line: impl Into<String>) {
        self.lines.push(Line::Text(line.into()));
    }

    /// A line or outline the labels keep clear of.
    pub fn seg(&mut self, pts: &[P], closed: bool) {
        self.items.push(ShapeItem::line(pts.to_vec(), closed));
    }

    /// A filled box the labels stay out of.
    pub fn area(&mut self, pts: Vec<P>) {
        self.items.push(ShapeItem::area(pts));
    }

    pub fn dot(&mut self, p: P) {
        self.items.push(ShapeItem::Dot { at: p, r: 0.05 });
        self.add(format!("\\fill {} circle ({});", at(p), num(0.05)));
    }

    /// A label beside p towards d, moved round p when that side is taken; or, fixed, anchored
    /// there whatever it touches.
    pub fn label(&mut self, p: P, tex: &str, d: P, fixed: bool, colour: Option<&str>) {
        let n = or(d.x.hypot(d.y), 1.);
        if let Some(colour) = colour.filter(|c| !c.is_empty()) {
            self.colours.insert(self.labels.len(), colour.to_owned());
        }
        self.labels.push(Label {
            at: P::new(p.x + d.x / n * 1e-4, p.y + d.y / n * 1e-4),
            tex: tex.to_owned(),
            anchor: anchor_for(d),
            around: (!fixed).then_some(p),
            optional: false,
        });
        self.lines.push(Line::Label(self.labels.len() - 1));
    }

    /// A fluid's fill over a closed outline, as the look has it.
    pub fn fill(&mut self, poly: &[P], f: &Fluid) {
        let path = format!(
            "{} -- cycle",
            poly.iter().map(|p| at(*p)).collect::<Vec<_>>().join(" -- ")
        );
        if self.look != "exam" {
            if f.id != "air" {
                self.add(format!("\\fill[{}] {path};", f.tint));
            }
            return;
        }
        match f.exam {
            Exam::Hatch | Exam::Dots => {
                self.patterns = true;
                let pattern = if f.exam == Exam::Hatch {
                    "north east lines"
                } else {
                    "dots"
                };
                self.add(format!(
                    "\\fill[pattern={pattern}, pattern color=black!60] {path};"
                ));
            }
            Exam::Dashes => {
                let (x0, x1) = (
                    min_of(poly.iter().map(|p| p.x)),
                    max_of(poly.iter().map(|p| p.x)),
                );
                let (y0, y1) = (
                    min_of(poly.iter().map(|p| p.y)),
                    max_of(poly.iter().map(|p| p.y)),
                );
                if y1 - y0 < 0.1 {
                    return;
                }
                self.add(format!("\\begin{{scope}}\\clip {path};"));
                self.add(format!(
                    "\\foreach \\y in {{{},{},...,{}}} \\draw[black!55, line width=0.3pt, dash pattern=on 2pt off 1.5pt] ({},\\y) -- ({},\\y);",
                    num(y1 - 0.1),
                    num(y1 - 0.25),
                    num(y0),
                    num(x0),
                    num(x1)
                ));
                self.add("\\end{scope}");
            }
            Exam::None => {}
        }
    }

    /// The ▽ mark with its apex on the free surface at p, and two short lines under it.
    pub fn surface(&mut self, p: P) {
        let P { x, y } = p;
        self.add(format!(
            "\\draw[line width=0.4pt, fill=white] ({},{}) -- ({},{}) -- {} -- cycle;",
            num(x - 0.12),
            num(y + 0.21),
            num(x + 0.12),
            num(y + 0.21),
            at(p)
        ));
        self.add(format!(
            "\\draw[line width=0.4pt] ({},{}) -- ({},{}) ({},{}) -- ({},{});",
            num(x - 0.15),
            num(y - 0.07),
            num(x + 0.15),
            num(y - 0.07),
            num(x - 0.08),
            num(y - 0.14),
            num(x + 0.08),
            num(y - 0.14)
        ));
        self.area(vec![
            P::new(x - 0.15, y - 0.14),
            P::new(x + 0.15, y - 0.14),
            P::new(x + 0.15, y + 0.21),
            P::new(x - 0.15, y + 0.21),
        ]);
    }

    /// A wall or the ground from p to q, its hatching on the left of p → q (side 1) or the
    /// right (−1).
    pub fn hatched(&mut self, p: P, q: P, side: f64) {
        let len = (q.x - p.x).hypot(q.y - p.y);
        let d = P::new((q.x - p.x) / len, (q.y - p.y) / len);
        let n = P::new(-d.y * side, d.x * side);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of ticks, at least one"
        )]
        let count = (len / 0.15).floor().max(1.) as u32;
        let ticks: Vec<String> = (0..count)
            .map(|i| {
                let along = 0.08 + f64::from(i) * 0.15;
                let a = P::new(p.x + d.x * along, p.y + d.y * along);
                format!(
                    "{} -- {}",
                    at(a),
                    at(P::new(
                        a.x + n.x * 0.14 - d.x * 0.1,
                        a.y + n.y * 0.14 - d.y * 0.1
                    ))
                )
            })
            .collect();
        self.add(format!("\\draw[thick] {} -- {};", at(p), at(q)));
        self.add(format!("\\draw[line width=0.3pt] {};", ticks.join(" ")));
        self.area(vec![
            p,
            q,
            P::new(q.x + n.x * 0.14, q.y + n.y * 0.14),
            P::new(p.x + n.x * 0.14, p.y + n.y * 0.14),
        ]);
    }

    /// A dimension from p to q set off by `off`, with extension lines from the points and its
    /// text beyond it.
    pub fn dimension(&mut self, p: P, q: P, off: P, tex: &str) {
        if (q.x - p.x).hypot(q.y - p.y) < 1e-6 {
            return;
        }
        let n = or(off.x.hypot(off.y), 1.);
        let e = P::new(off.x / n * 0.1, off.y / n * 0.1);
        let (a, b) = (p.plus(off), q.plus(off));
        // extension lines from a little off the points, past the dimension line
        let gap = (n / 3.).min(0.1);
        let from = |o: P| at(P::new(o.x + off.x / n * gap, o.y + off.y / n * gap));
        self.add(format!(
            "\\draw[line width=0.3pt] {} -- {} {} -- {};",
            from(p),
            at(a.plus(e)),
            from(q),
            at(b.plus(e))
        ));
        self.add(format!(
            "\\draw[<->, line width=0.4pt] {} -- {};",
            at(a),
            at(b)
        ));
        self.seg(&[a, b], false);
        self.label(
            P::new((a.x + b.x) / 2. + e.x * 0.5, (a.y + b.y) / 2. + e.y * 0.5),
            tex,
            off,
            true,
            None,
        );
    }

    /// The code with each label where it's placed, the labels as placed (their text as measured)
    /// and the shapes.
    pub fn finish(&self) -> Finished {
        let shapes = shapes_of(self.items.iter().map(|item| (item, P::default())));
        let as_measured = |i: usize| Label {
            tex: measured(&self.labels[i].tex),
            ..self.labels[i].clone()
        };
        // the fixed labels (dimensions') first, so the others keep clear of them
        let mut order: Vec<usize> = (0..self.labels.len()).collect();
        order.sort_by_key(|i| self.labels[*i].around.is_some());
        let queue: Vec<(Label, P)> = order
            .iter()
            .map(|i| (as_measured(*i), P::default()))
            .collect();
        let in_order = place_labels(&queue, &shapes);
        let mut placed: Vec<Option<Label>> = vec![None; self.labels.len()];
        for (k, i) in order.iter().enumerate() {
            placed[*i].clone_from(&in_order[k]);
        }
        let body = self
            .lines
            .iter()
            .map(|line| match line {
                Line::Text(text) => text.clone(),
                Line::Label(i) => {
                    let p = placed[*i].as_ref().unwrap_or(&self.labels[*i]);
                    // on an exam paper's black and white, a label over a fluid's lines sits on
                    // white, as the papers' do
                    format!(
                        "\\node[anchor={}{}{}] at {} {{{}}};",
                        p.anchor.name(),
                        if self.look == "exam" {
                            ", fill=white"
                        } else {
                            ""
                        },
                        self.colours
                            .get(i)
                            .map(|c| format!(", {c}"))
                            .unwrap_or_default(),
                        at(p.at),
                        self.labels[*i].tex
                    )
                }
            })
            .collect();
        let labels = placed
            .into_iter()
            .enumerate()
            .map(|(i, l)| l.unwrap_or_else(|| as_measured(i)))
            .collect();
        Finished {
            body,
            patterns: self.patterns,
            labels,
            shapes,
        }
    }
}

/// The results under the figure, one line each, centred under x and below everything drawn so
/// far; the labels keep clear of them.
/// ponytail: their box is guessed from the longest line (about 1.8 mm a character), as 2.8's was.
pub(crate) fn results(sc: &mut Sc, x: f64, parts: &[String]) {
    static MARKUP: Pattern = LazyLock::new(|| Regex::new(r"\\[a-zA-Z]+|[{}$^_]").ok());
    if parts.is_empty() {
        return;
    }
    let ys = sc.items.iter().flat_map(|item| match item {
        ShapeItem::Line { pts, .. } => pts.iter().map(|p| p.y).collect(),
        ShapeItem::Arc { c, r, .. } => vec![c.y - r],
        ShapeItem::Dot { at, r } => vec![at.y - r],
        ShapeItem::Pic { .. } => Vec::new(),
    });
    let y = min_of(ys).min(0.) - 0.55;
    let longest = parts
        .iter()
        .map(|p| replace_all(&MARKUP, p, "").encode_utf16().count())
        .max()
        .unwrap_or(0);
    #[allow(clippy::cast_precision_loss, reason = "a line's length")]
    let w = longest as f64 * 0.18;
    #[allow(clippy::cast_precision_loss, reason = "a few lines")]
    let lines = parts.len() as f64;
    sc.add(format!(
        "\\node[anchor=north, align=center] at {} {{{}}};",
        at(P::new(x, y)),
        parts.join(";\\\\ ")
    ));
    sc.area(vec![
        P::new(x - w / 2., y),
        P::new(x + w / 2., y),
        P::new(x + w / 2., y - lines * 0.42),
        P::new(x - w / 2., y - lines * 0.42),
    ]);
}

/// The picture around a scene's lines, with the libraries its fills need.
pub(crate) fn picture_of(sc: &Sc, comments: &[String], siunitx: bool) -> Drawn {
    let done = sc.finish();
    let mut lines: Vec<String> = comments.iter().map(|c| format!("% {c}")).collect();
    lines.push("\\begin{tikzpicture}[>={Stealth[length=1.6mm]}, font=\\footnotesize]".into());
    lines.extend(done.body);
    lines.push("\\end{tikzpicture}".into());
    lines.push(String::new());
    let mut packages = vec!["tikz".to_owned()];
    if siunitx {
        packages.push("siunitx".into());
    }
    let mut libraries = vec!["arrows.meta".to_owned(), "babel".to_owned()];
    if done.patterns {
        libraries.push("patterns".into());
    }
    Drawn {
        code: DiagramCode {
            body: lines.join("\n"),
            packages,
            libraries,
        },
        labels: done.labels,
        shapes: done.shapes,
    }
}

/// The values in order without repeats, as `[...new Set(values)]` keeps them.
pub(crate) fn unique(values: &[f64]) -> Vec<f64> {
    let mut seen = BTreeSet::new();
    values
        .iter()
        .copied()
        // 0 and −0 are one value in a Set
        .filter(|v| seen.insert((*v + 0.).to_bits()))
        .collect()
}
