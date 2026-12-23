//! The vector drawing as TikZ, line for line as 2.8 writes it (`modes/vectors/code.ts`): a named
//! `\coordinate` for each point (a constructed one with the calc library, so it stays exact in the
//! code too), `\draw[->, very thick, blue]` for a vector, `\fill … circle (2pt)` for a dot with its
//! label as a node, and each panel in a scope shifted right with its caption under it.

mod items;

use super::labels::{Spot, place_vector_labels};
use super::model::{
    Construction, Dash, Frame, Places, Stroke, TIPS, TextStyle, Tips, VPoint, VectorModel,
    clip_line, placed,
};
use crate::format::{DiagramCode, js_number};
use crate::studios::kit::{
    P, Thickness, as_thickness, at, colour_option, label_tex, num, width_option,
};
use crate::units::maths_packages;
use regex::{Captures, Regex};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// The drawing's look: what each item without its own takes. A default left out is TikZ's.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VectorStyle {
    pub scale: f64,
    /// The canvas's grid step, in cm.
    pub grid: f64,
    /// The arrow tip of a vector or axis with none of its own, written `>=stealth`.
    pub tips: String,
    pub tip_size: f64,
    /// The thickness of lines, segments, polygons and marks.
    pub width: Option<Thickness>,
    pub vector_width: Option<Thickness>,
    pub colour: Option<String>,
    /// A dot's radius in pt.
    pub point_size: f64,
    /// How `\mathbf{a}` in a label is written; bold (as typed) when left out.
    pub notation: Option<&'static str>,
}

pub(crate) const GRIDS: [f64; 3] = [0.25, 0.5, 1.];

/// How a vector's name is written: `(id, command, label, package)`.
pub(crate) const NOTATIONS: [(&str, &str, &str, Option<&str>); 4] = [
    ("bold", "\\mathbf", "Bold, \\mathbf{a}", None),
    ("vec", "\\vec", "Arrow, \\vec{a}", None),
    (
        "arrow",
        "\\overrightarrow",
        "Long arrow, \\overrightarrow{OA}",
        None,
    ),
    ("vv", "\\vv", "esvect, \\vv{a}", Some("esvect")),
];

fn notation(id: &str) -> Option<(&'static str, &'static str, Option<&'static str>)> {
    NOTATIONS
        .iter()
        .find(|n| n.0 == id)
        .map(|n| (n.0, n.1, n.3))
}

/// A label's TeX with its vector names in a notation.
pub(crate) fn notate(tex: &str, style: Option<&str>) -> String {
    static BOLD: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\\mathbf(\s*\{)").ok());
    let Some((_, command, _)) = style.filter(|n| *n != "bold").and_then(notation) else {
        return tex.to_owned();
    };
    let Some(bold) = BOLD.as_ref() else {
        return tex.to_owned();
    };
    bold.replace_all(tex, |c: &Captures| format!("{command}{}", &c[1]))
        .into_owned()
}

/// A length or coordinate typed in, kept within ±1 m (in pt, its 2845 pt), so TeX can draw it.
pub(crate) fn in_reach(value: f64, pt: bool) -> f64 {
    let most = if pt { 100. * 72.27 / 2.54 } else { 100. };
    value.clamp(-most, most)
}

/// Whether a Style says how thick vectors are: Normal is kept as null, so only a drawing from
/// before there was a vector thickness has none, and its new vectors are very thick.
pub(crate) fn styled_vectors(raw: &Map<String, Value>) -> bool {
    raw.contains_key("vectorWidth")
}

pub(crate) fn read_style(raw: &Map<String, Value>) -> VectorStyle {
    let in_range = |key: &str, min: f64, max: f64, fallback: f64| {
        raw.get(key)
            .and_then(Value::as_f64)
            .filter(|v| *v >= min && *v <= max)
            .unwrap_or(fallback)
    };
    let tips = raw
        .get("tips")
        .and_then(Value::as_str)
        .filter(|t| TIPS.contains(t) && *t != "none")
        .unwrap_or("stealth");
    VectorStyle {
        scale: in_range("scale", 0.2, 5., 1.),
        grid: raw
            .get("grid")
            .and_then(Value::as_f64)
            .filter(|g| GRIDS.contains(g))
            .unwrap_or(0.5),
        tips: tips.to_owned(),
        tip_size: in_range("tipSize", 0.2, 5., 1.),
        width: as_thickness(raw.get("width")),
        vector_width: as_thickness(raw.get("vectorWidth")),
        colour: raw
            .get("colour")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_owned),
        point_size: in_range("pointSize", 0.2, 20., 2.),
        notation: raw
            .get("notation")
            .and_then(Value::as_str)
            .and_then(notation)
            .map(|n| n.0)
            .filter(|n| *n != "bold"),
    }
}

fn safe_name(name: &str) -> String {
    let clean: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    if clean.is_empty() { "P".into() } else { clean }
}

/// Each point's name in the code: unique in its panel, a second A written A2.
pub(crate) fn code_names(model: &VectorModel) -> HashMap<String, String> {
    let mut names = HashMap::new();
    for panel in &model.panels {
        let mut taken: HashSet<String> = HashSet::new();
        for p in model.points.iter().filter(|p| p.panel == panel.id) {
            let base = safe_name(&p.name);
            let mut name = base.clone();
            let mut n = 2;
            while taken.contains(&name) {
                name = format!("{base}{n}");
                n += 1;
            }
            taken.insert(name.clone());
            names.insert(p.id.clone(), name);
        }
    }
    names
}

fn dash_option(dash: Option<&Dash>) -> String {
    match dash {
        None => String::new(),
        Some(Dash::Named(name)) if name == "solid" => String::new(),
        Some(Dash::Named(name)) => name.clone(),
        Some(Dash::Pattern([on, off])) => {
            format!("dash pattern=on {}pt off {}pt", num(*on), num(*off))
        }
    }
}

fn opacity_option(opacity: Option<f64>, key: &str) -> String {
    match opacity {
        Some(o) if o < 1. => format!("{key}={}", num(o)),
        _ => String::new(),
    }
}

/// A label's font and colour as node options.
fn text_options(t: &TextStyle) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(size) = t
        .size
        .as_deref()
        .filter(|s| !s.is_empty() && *s != "normalsize")
    {
        out.push(format!("font=\\{size}"));
    }
    out.push(colour_option(t.colour.as_deref(), "color"));
    out.retain(|o| !o.is_empty());
    out
}

fn bracket(options: &[String]) -> String {
    let kept: Vec<&str> = options
        .iter()
        .map(String::as_str)
        .filter(|o| !o.is_empty())
        .collect();
    if kept.is_empty() {
        String::new()
    } else {
        format!("[{}]", kept.join(", "))
    }
}

/// The fraction m/(m+n) as calc takes it: `{1/3}` for whole numbers, else a decimal.
fn fraction(m: f64, n: f64) -> String {
    if m.fract() == 0. && n.fract() == 0. && m + n != 0. {
        format!("{{{}/{}}}", js_number(m), js_number(m + n))
    } else {
        num(if m + n == 0. { 0.5 } else { m / (m + n) })
    }
}

fn on(flag: Option<bool>) -> bool {
    flag == Some(true)
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "what the picture needs loaded, each on its own"
)]
struct Writer<'a> {
    model: &'a VectorModel,
    style: &'a VectorStyle,
    places: &'a Places,
    names: HashMap<String, String>,
    spots: HashMap<String, Spot>,
    texts: Vec<String>,
    calc: bool,
    meta: bool,
    markings: bool,
    angles: bool,
}

impl Writer<'_> {
    /// A text as it's written, its vector names in the Style's notation.
    fn tex(&mut self, text: &str) -> String {
        let written = label_tex(&notate(text, self.style.notation));
        self.texts.push(written.clone());
        written
    }

    fn plain(&self, id: &str) -> &str {
        self.names.get(id).map_or("O", String::as_str)
    }

    fn name(&self, id: &str) -> String {
        format!("({})", self.plain(id))
    }

    fn place(&self, id: &str) -> P {
        self.places.get(id).copied().unwrap_or_default()
    }

    /// Points that aren't anywhere now (parallel lines' meet) are left out with what's drawn on them.
    fn there(&self, id: &str) -> bool {
        placed(self.places.get(id))
    }

    /// A tip as arrows.meta writes it: `Stealth`, `Triangle[open, scale=1.5]`.
    #[allow(clippy::float_cmp, reason = "exactly the usual size is left unwritten")]
    fn tip_code(&mut self, tip: &str, size: f64) -> String {
        self.meta = true;
        let (name, option) = match tip {
            "latex" => ("Latex", None),
            "to" => ("To", None),
            "triangle" => ("Triangle", None),
            "open triangle" => ("Triangle", Some("open")),
            "bar" => ("Bar", None),
            _ => ("Stealth", None),
        };
        let mut options: Vec<String> = option.map(str::to_owned).into_iter().collect();
        if size != 1. {
            options.push(format!("scale={}", num(size)));
        }
        if options.is_empty() {
            name.to_owned()
        } else {
            format!("{name}[{}]", options.join(", "))
        }
    }

    /// The arrow option of a line: `->` for the Style's tip at the end, else each end's tip
    /// (`{Bar}-{Latex}`); empty for none.
    fn arrow_option(&mut self, t: &Tips, style_end: bool) -> String {
        let start = t.start.as_deref().filter(|s| !s.is_empty() && *s != "none");
        if start.is_none() && t.end.is_none() && t.tip_size.is_none() {
            return if style_end {
                "->".into()
            } else {
                String::new()
            };
        }
        let end = match t.end.as_deref() {
            Some(end) => end,
            None if style_end => self.style.tips.as_str(),
            None => "none",
        };
        if start.is_none() && end == "none" {
            return String::new();
        }
        let size = t.tip_size.unwrap_or(self.style.tip_size);
        let start = start.map(|s| format!("{{{}}}", self.tip_code(s, size)));
        let end = (end != "none").then(|| format!("{{{}}}", self.tip_code(end, size)));
        format!("{}-{}", start.unwrap_or_default(), end.unwrap_or_default())
    }

    /// An arrow halfway along, pointing the way the line runs, and equal-length ticks across the
    /// middle.
    fn middle_option(&mut self, t: &Tips, ticks: Option<f64>) -> String {
        let mut marks = Vec::new();
        if on(t.middle) {
            let tip = t
                .end
                .as_deref()
                .filter(|e| !e.is_empty() && *e != "none")
                .unwrap_or(self.style.tips.as_str());
            let tip = self.tip_code(tip, t.tip_size.unwrap_or(self.style.tip_size));
            marks.push(format!("mark=at position 0.5 with {{\\arrow{{{tip}}}}}"));
        }
        let n = crate::format::js_round(ticks.unwrap_or(0.)).clamp(0., 3.);
        if n >= 1. {
            // 2pt apart, 6pt long; [-] so a vector's tips aren't drawn on them
            let strokes: Vec<String> = (0..3u8)
                .map(f64::from)
                .filter(|i| *i < n)
                .map(|i| format!("({}pt,-3pt) -- ++(0,6pt)", num((i - (n - 1.) / 2.) * 2.)))
                .collect();
            marks.push(format!(
                "mark=at position 0.5 with {{\\draw[-] {};}}",
                strokes.join(" ")
            ));
        }
        if marks.is_empty() {
            return String::new();
        }
        self.markings = true;
        format!(
            "postaction={{decorate, decoration={{markings, {}}}}}",
            marks.join(", ")
        )
    }

    /// A line's thickness, dashes, colour and opacity, each its own or the Style's.
    fn stroke_options(
        &self,
        s: &Stroke,
        width: Option<&Thickness>,
        dash: Option<&Dash>,
    ) -> [String; 4] {
        let dashed = Dash::Named("dashed".into());
        let dash = s
            .dash
            .as_ref()
            .or(if on(s.dashed) { Some(&dashed) } else { dash });
        [
            width_option(s.width.as_ref().or(width)),
            dash_option(dash),
            colour_option(
                s.colour.as_deref().or(self.style.colour.as_deref()),
                "color",
            ),
            opacity_option(s.opacity, "opacity"),
        ]
    }

    fn look(&self, s: &Stroke) -> [String; 4] {
        self.stroke_options(s, self.style.width.as_ref(), None)
    }

    fn construction_code(&mut self, c: &Construction, p: &VPoint) -> String {
        let r = |this: &Self, id: &str| this.name(id);
        match c {
            Construction::Intercept { .. } => return at(self.place(&p.id)),
            Construction::Meet { a, b, c, d } => {
                return format!(
                    "(intersection of {}--{} and {}--{})",
                    self.plain(a),
                    self.plain(b),
                    self.plain(c),
                    self.plain(d)
                );
            }
            _ => {}
        }
        self.calc = true;
        let from = |this: &Self, o: &Option<String>| {
            o.as_deref()
                .filter(|o| !o.is_empty())
                .map(|o| r(this, o))
                .unwrap_or_default()
        };
        match c {
            Construction::Mid { a, b } => format!("(${}!0.5!{}$)", r(self, a), r(self, b)),
            Construction::Ratio { a, b, m, n, .. } => {
                format!("(${}!{}!{}$)", r(self, a), fraction(*m, *n), r(self, b))
            }
            Construction::Foot { p, a, b } => {
                format!("(${}!{}!{}$)", r(self, a), r(self, p), r(self, b))
            }
            Construction::Sum { u, v, o } => {
                let o = from(self, o);
                let minus = if o.is_empty() {
                    String::new()
                } else {
                    format!("-{o}")
                };
                format!("(${}+{}{minus}$)", r(self, u), r(self, v))
            }
            Construction::Diff { u, v, o } => {
                let o = from(self, o);
                if o.is_empty() {
                    format!("(${}-{}$)", r(self, v), r(self, u))
                } else {
                    format!("(${o}+{}-{}$)", r(self, v), r(self, u))
                }
            }
            Construction::Scale { a, b, k } => {
                format!("(${}!{}!{}$)", r(self, a), num(*k), r(self, b))
            }
            // twice the way to the foot
            Construction::Reflect { p, a, b } => format!(
                "(${}!2!(${}!{}!{}$)$)",
                r(self, p),
                r(self, a),
                r(self, p),
                r(self, b)
            ),
            // AB from P, turned a quarter about P
            Construction::Perp { p, a, b } => format!(
                "(${}!1!90:(${}+{}-{}$)$)",
                r(self, p),
                r(self, p),
                r(self, b),
                r(self, a)
            ),
            Construction::Intercept { .. } | Construction::Meet { .. } => String::new(),
        }
    }
}

/// The numbers an axis is ticked at: each step but 0, or where that is over sixty, every 2nd, 5th,
/// 10th… along the whole axis.
pub(crate) fn tick_values(from: f64, to: f64, step: f64) -> Vec<f64> {
    let (from, to) = (from.min(to), from.max(to));
    let steps = (to - from) / step;
    if !steps.is_finite() || steps <= 0. {
        return Vec::new();
    }
    let mut every = 1.;
    for i in 0i32.. {
        every = [1., 2., 5.][i.rem_euclid(3) as usize] * 10f64.powi(i / 3);
        // 0 isn't ticked, so 61 steps can be 60 ticks
        if steps / every <= 61. {
            break;
        }
    }
    let step = step * every;
    let mut out = Vec::new();
    let mut k = (from / step).floor() + 1.;
    while k * step < to {
        if k != 0. {
            out.push(k * step);
        }
        k += 1.;
    }
    out
}

/// Points in an order where each comes after its parents.
fn ordered(model: &VectorModel) -> Vec<&VPoint> {
    fn visit<'a>(
        p: &'a VPoint,
        depth: usize,
        model: &'a VectorModel,
        by_id: &HashMap<&str, &'a VPoint>,
        done: &mut HashSet<&'a str>,
        out: &mut Vec<&'a VPoint>,
    ) {
        if done.contains(p.id.as_str()) || depth > model.points.len() {
            return;
        }
        if let Some(of) = &p.of {
            for parent in of.parents() {
                if let Some(parent) = by_id.get(parent) {
                    visit(parent, depth + 1, model, by_id, done, out);
                }
            }
        }
        done.insert(&p.id);
        out.push(p);
    }
    let by_id: HashMap<&str, &VPoint> = model.points.iter().map(|p| (p.id.as_str(), p)).collect();
    let (mut done, mut out) = (HashSet::new(), Vec::new());
    for p in &model.points {
        visit(p, 0, model, &by_id, &mut done, &mut out);
    }
    out
}

#[allow(
    clippy::float_cmp,
    reason = "exactly the usual scale and tip size are left unwritten"
)]
pub(crate) fn vector_code(model: &VectorModel, style: &VectorStyle) -> DiagramCode {
    let places = model.resolve();
    let mut w = Writer {
        model,
        style,
        places: &places,
        names: code_names(model),
        // labels with no side, or beside their arrow, where they're clear (as the canvas draws them)
        spots: place_vector_labels(model, style, &places),
        texts: Vec::new(),
        calc: false,
        meta: false,
        markings: false,
        angles: false,
    };
    let ordered = ordered(model);
    let mut body = vec![String::new()];
    let said = |text: &Option<String>| text.as_deref().is_some_and(|t| !t.is_empty());
    let scoped = model.panels.len() > 1
        || model
            .panels
            .iter()
            .any(|p| p.shift != 0. || said(&p.caption));
    for panel in &model.panels {
        let mut lines = w.panel_lines(&panel.id, &ordered);
        if let Some(caption) = panel.caption.as_deref().filter(|c| !c.trim().is_empty()) {
            let f = model.frame_of(&panel.id, &places);
            // under what's drawn: the axes' ends, or the points
            let under = if model.has_axes(&panel.id) { 0.6 } else { 0. };
            let caption = w.tex(caption);
            lines.push(format!(
                "\\node at ({},{}) {{{caption}}};",
                num((f.min_x + f.max_x) / 2.),
                num(f.min_y - under)
            ));
        }
        if scoped {
            body.push(format!(
                "  \\begin{{scope}}{}",
                if panel.shift == 0. || panel.shift.is_nan() {
                    String::new()
                } else {
                    format!("[xshift={}cm]", num(panel.shift))
                }
            ));
            body.extend(lines.iter().map(|l| format!("    {l}")));
            body.push("  \\end{scope}".into());
        } else {
            body.extend(lines.iter().map(|l| format!("  {l}")));
        }
    }
    // the Style's tip: TikZ's own stealth, latex or to at the usual size, else arrows.meta's
    let tips = if matches!(style.tips.as_str(), "stealth" | "latex" | "to") && style.tip_size == 1.
    {
        style.tips.clone()
    } else {
        format!("{{{}}}", w.tip_code(&style.tips, style.tip_size))
    };
    let mut options = Vec::new();
    if style.scale != 1. {
        options.push(format!("scale={}", num(style.scale)));
    }
    options.push(format!(">={tips}"));
    body[0] = format!("\\begin{{tikzpicture}}[{}]", options.join(", "));
    body.push("\\end{tikzpicture}".into());
    body.push(String::new());
    let libraries = [
        (w.calc, "calc"),
        (w.meta, "arrows.meta"),
        (w.markings, "decorations.markings"),
        (w.angles, "angles"),
    ]
    .into_iter()
    .filter(|(used, _)| *used)
    .map(|(_, name)| name.to_owned())
    .collect();
    let mut packages = vec!["tikz".to_owned()];
    // \vv is esvect's
    if let Some((_, command, Some(package))) = style.notation.and_then(notation)
        && w.texts.iter().any(|t| t.contains(command))
    {
        packages.push(package.to_owned());
    }
    packages.extend(maths_packages(&w.texts));
    DiagramCode {
        body: body.join("\n"),
        packages,
        libraries,
    }
}

/// The ends of the line ax + by + c = 0 at a frame; `None` when there's no line (a = b = 0) or it
/// misses the frame.
pub(crate) fn eq_line_ends(a: f64, b: f64, c: f64, frame: Frame) -> Option<(P, P)> {
    let n2 = a * a + b * b;
    if n2 < 1e-24 || n2.is_nan() {
        return None;
    }
    // the point on it nearest the origin, and along it
    let near = P::new(-a * c / n2, -b * c / n2);
    let (p, q) = clip_line(near, P::new(near.x - b, near.y + a), frame)?;
    let inside = |q: P| {
        q.x >= frame.min_x - 1e-9
            && q.x <= frame.max_x + 1e-9
            && q.y >= frame.min_y - 1e-9
            && q.y <= frame.max_y + 1e-9
    };
    if !inside(p) || !inside(q) {
        return None;
    }
    // left to right (upwards when it's upright), so a label's place along it doesn't hang on the
    // signs of a, b and c
    if q.x < p.x - 1e-9 || ((q.x - p.x).abs() <= 1e-9 && q.y < p.y) {
        Some((q, p))
    } else {
        Some((p, q))
    }
}
