//! The inspector for what's selected in a vector drawing (2.8's `VectorInspector`): each item's
//! own fields, then its rarer ones in a fold. `fields.rs` takes what is typed into them.

use super::code::{VectorStyle, read_style};
use super::edit::{list, text};
use super::group::movers_of;
use super::model::{FONT_SIZES, Item, SIDES, TIPS, VectorModel};
use crate::format::{Drawing, js_round};
use crate::i18n::{t, tf};
use crate::studio::{Field, FieldKind, FieldValue, Inspector};
use crate::studios::kit::WIDTHS;
use serde_json::Value;
use spectrum_ui::i18n::diagram::maths::Key;

/// `en`'s words in the UI's locale (`diagram::maths`).
fn words(en: &str) -> &str {
    crate::studios::form::words::<Key>(en)
}

pub(super) fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

pub(super) fn options(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

fn named<'a>(
    first: &[(&str, &str)],
    names: impl IntoIterator<Item = &'a str>,
) -> Vec<(String, String)> {
    let mut out = options(first);
    out.extend(names.into_iter().map(|n| (n.to_owned(), capital(n))));
    out
}

fn tips(first: &[(&str, &str)], none: bool) -> Vec<(String, String)> {
    named(first, TIPS.into_iter().filter(|t| none || *t != "none"))
}

pub(super) fn sizes() -> Vec<(String, String)> {
    FONT_SIZES
        .iter()
        .map(|s| ((*s).to_owned(), format!("\\{s}")))
        .collect()
}

/// The rows of an inspector, in order; `fold` is the fold the next rows go in.
#[derive(Default)]
pub(super) struct Rows {
    pub fields: Vec<Field>,
    pub fold: Option<&'static str>,
}

impl Rows {
    /// A row: its label, choices and fold in the UI's language.
    fn push(&mut self, id: &str, label: &str, kind: FieldKind, value: FieldValue) {
        let kind = match kind {
            FieldKind::Choice(options) => FieldKind::Choice(
                options
                    .into_iter()
                    .map(|(value, label)| {
                        let label = words(&label).to_owned();
                        (value, label)
                    })
                    .collect(),
            ),
            kind => kind,
        };
        self.fields.push(Field {
            id: id.to_owned(),
            label: words(label).to_owned(),
            kind,
            value,
            fold: self.fold.map(words),
        });
    }

    pub fn text(&mut self, id: &str, label: &str, value: &str) {
        self.push(
            id,
            label,
            FieldKind::Text,
            FieldValue::Text(value.to_owned()),
        );
    }

    pub fn number(&mut self, id: &str, label: &str, value: f64) {
        self.push(id, label, FieldKind::Number, FieldValue::Number(value));
    }

    pub fn toggle(&mut self, id: &str, label: &str, on: bool) {
        self.push(id, label, FieldKind::Toggle, FieldValue::On(on));
    }

    pub fn choice(&mut self, id: &str, label: &str, options: Vec<(String, String)>, value: &str) {
        self.push(
            id,
            label,
            FieldKind::Choice(options),
            FieldValue::Text(value.to_owned()),
        );
    }

    /// A thickness: a TikZ name, a width in pt, or the fallback.
    pub fn thickness(&mut self, id: &str, label: &str, value: Option<&Value>, fallback: &str) {
        let mut options = named(&[("", fallback)], WIDTHS);
        options.push(("pt".into(), "In pt".into()));
        let chosen = match value {
            Some(Value::String(name)) => name.as_str(),
            Some(Value::Number(_)) => "pt",
            _ => "",
        };
        self.choice(id, label, options, chosen);
        if let Some(pt) = value.and_then(Value::as_f64) {
            self.number(&format!("{id}Pt"), &format!("{} (pt)", words(label)), pt);
        }
    }

    /// A line's colour and thickness.
    fn stroke(&mut self, v: &Value, width_fallback: &str) {
        self.text("colour", "Colour", text(v, "colour"));
        self.thickness("width", "Thickness", v.get("width"), width_fallback);
    }

    /// A line's dashes and opacity, the rarer half of its look; `dash` is the dashes it has when
    /// none are set (a drop's are dashed).
    fn line_look(&mut self, v: &Value, dash: &str) {
        let chosen = match v.get("dash") {
            Some(Value::String(name)) => name.as_str(),
            Some(Value::Array(_)) => "custom",
            _ if on(v, "dashed") => "dashed",
            _ => dash,
        };
        let names = [
            ("solid", "Solid"),
            ("dashed", "Dashed"),
            ("dotted", "Dotted"),
            ("dash dot", "Dash dot"),
            ("custom", "Custom"),
        ];
        self.choice("dash", "Dashes", options(&names), chosen);
        if let Some([on, off]) = v.get("dash").and_then(Value::as_array).map(Vec::as_slice) {
            self.number("dashOn", "Dash on (pt)", on.as_f64().unwrap_or(3.));
            self.number("dashOff", "Dash off (pt)", off.as_f64().unwrap_or(2.));
        }
        self.number("opacity", "Opacity", number(v, "opacity").unwrap_or(1.));
    }

    /// A label's text and side: a point's, or a line's (edge), which can also sit beside the arrow.
    fn label_main(&mut self, label: Option<&Value>, edge: bool) {
        self.text("label", "Label", label.map_or("", |l| text(l, "text")));
        if let Some(label) = label {
            let first: &[(&str, &str)] = if edge {
                &[
                    ("", "Where it’s clear"),
                    ("beside", "Beside the arrow, left or right"),
                ]
            } else {
                &[("", "Where it’s clear")]
            };
            self.choice(
                "side",
                "Label sits",
                named(first, SIDES),
                text(label, "side"),
            );
        }
    }

    /// A label's rarer settings: a point's distance (once it has a side) or a line's place along
    /// it, its size and colour.
    fn label_look(&mut self, label: Option<&Value>, edge: bool) {
        let Some(label) = label else {
            return;
        };
        if edge {
            self.number(
                "pos",
                "Label along it (0 to 1)",
                number(label, "pos").unwrap_or(0.5),
            );
        } else if !text(label, "side").is_empty() {
            self.number(
                "dist",
                "Label distance (pt)",
                number(label, "dist").unwrap_or(0.),
            );
        }
        self.text_look(label);
    }

    /// A label's size and colour.
    fn text_look(&mut self, look: &Value) {
        let size = Some(text(look, "size")).filter(|s| !s.is_empty());
        self.choice("size", "Text size", sizes(), size.unwrap_or("normalsize"));
        self.text("textColour", "Text colour", text(look, "colour"));
    }

    fn fill(&mut self, v: &Value) {
        self.text("fill", "Fill", text(v, "fill"));
    }
}

pub(super) fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

pub(super) fn on(v: &Value, key: &str) -> bool {
    v.get(key) == Some(&Value::Bool(true))
}

fn point_rows(rows: &mut Rows, p: &Value, style: &VectorStyle) {
    rows.text("name", "Name", text(p, "name"));
    rows.label_main(p.get("label"), false);
    rows.toggle("dot", "Dot", on(p, "dot"));
    let of = &p["of"];
    match text(of, "kind") {
        "ratio" => {
            rows.number("m", "Ratio m", number(of, "m").unwrap_or(1.));
            rows.number("n", "Ratio n", number(of, "n").unwrap_or(1.));
            let marks = Some(text(of, "marks")).filter(|m| !m.is_empty());
            rows.choice(
                "marks",
                "Ratio labels",
                named(&[("none", "None")], SIDES),
                marks.unwrap_or("none"),
            );
        }
        "scale" => rows.number("k", "k", number(of, "k").unwrap_or(2.)),
        "" => {
            rows.number("x", "x", number(p, "x").unwrap_or(0.));
            rows.number("y", "y", number(p, "y").unwrap_or(0.));
        }
        _ => {}
    }
    rows.fold = Some("Dot and label look");
    if on(p, "dot") {
        let shapes = [("filled", "Filled"), ("open", "Open"), ("cross", "Cross")];
        let shape = Some(text(p, "shape")).filter(|s| !s.is_empty());
        rows.choice(
            "shape",
            "Shape",
            options(&shapes),
            shape.unwrap_or("filled"),
        );
        let size = number(p, "size").unwrap_or(style.point_size);
        rows.number("pointSize", "Dot size (pt)", size);
        rows.text("colour", "Colour", text(p, "colour"));
    }
    rows.label_look(p.get("label"), false);
}

const LINK_KINDS: [(&str, &str); 4] = [
    ("vector", "Vector"),
    ("segment", "Segment"),
    ("line", "Line through the points"),
    ("highlight", "Highlighted segment"),
];

fn link_rows(rows: &mut Rows, link: &Value, style: &VectorStyle) {
    let kind = text(link, "kind");
    let (vector, highlight) = (kind == "vector", kind == "highlight");
    rows.choice("kind", "Kind", options(&LINK_KINDS), kind);
    if highlight {
        rows.text("colour", "Colour", text(link, "colour"));
        rows.thickness("width", "Thickness", link.get("width"), "2.5 pt");
        rows.fold = Some("Dashes and opacity");
        rows.line_look(link, "solid");
        return;
    }
    rows.stroke(link, "As in Style");
    // a vector's end tip is the Style's unless set
    let end = match link.get("end").and_then(Value::as_str) {
        Some(end) => end,
        None if vector => "",
        None => "none",
    };
    let first: &[(&str, &str)] = if vector { &[("", "As in Style")] } else { &[] };
    rows.choice("end", "End tip", tips(first, true), end);
    rows.label_main(link.get("label"), true);
    rows.fold = Some("Dashes, tips, ticks and label look");
    rows.line_look(link, "solid");
    let start = Some(text(link, "start")).filter(|s| !s.is_empty());
    rows.choice(
        "start",
        "Start tip",
        tips(&[], true),
        start.unwrap_or("none"),
    );
    rows.toggle(
        "double",
        "Double-headed",
        start.is_some_and(|s| s != "none"),
    );
    rows.toggle("middle", "Arrow at the middle", on(link, "middle"));
    rows.number(
        "tipSize",
        "Tip size",
        number(link, "tipSize").unwrap_or(style.tip_size),
    );
    if kind != "line" {
        let ticks = [("0", "None"), ("1", "One"), ("2", "Two"), ("3", "Three")];
        let n = js_round(number(link, "ticks").unwrap_or(0.)).clamp(0., 3.);
        rows.choice(
            "ticks",
            "Equal-length ticks",
            options(&ticks),
            &format!("{n}"),
        );
    }
    rows.label_look(link.get("label"), true);
}

fn axes_rows(rows: &mut Rows, axes: &Value) {
    let end = |key: &str, at: usize| axes[key].get(at).and_then(Value::as_f64).unwrap_or(0.);
    rows.number("x0", "x from", end("x", 0));
    rows.number("x1", "x to", end("x", 1));
    rows.number("y0", "y from", end("y", 0));
    rows.number("y1", "y to", end("y", 1));
    let name = |at: usize, fallback: &'static str| {
        axes["names"]
            .get(at)
            .and_then(Value::as_str)
            .unwrap_or(fallback)
    };
    rows.text("xName", "x axis", name(0, "$x$"));
    rows.text("yName", "y axis", name(1, "$y$"));
    rows.toggle("ticks", "Ticks and numbers", on(axes, "ticks"));
    rows.toggle("origin", "O at the origin", on(axes, "origin"));
    rows.toggle("grid", "Grid", on(axes, "grid"));
    rows.fold = Some("Ticks, colour, tips and grid look");
    if on(axes, "ticks") {
        rows.number("step", "Step", number(axes, "step").unwrap_or(1.));
        rows.number(
            "tick",
            "Tick length (cm)",
            number(axes, "tick").unwrap_or(0.08),
        );
        let numbers = Some(text(axes, "numbers")).filter(|s| !s.is_empty());
        rows.choice(
            "numbers",
            "Number size",
            sizes(),
            numbers.unwrap_or("small"),
        );
    }
    rows.text("colour", "Colour", text(axes, "colour"));
    rows.thickness("width", "Thickness", axes.get("width"), "Normal");
    rows.choice(
        "tip",
        "Arrow tips",
        tips(&[("", "As in Style")], true),
        text(axes, "tip"),
    );
    if on(axes, "grid") {
        rows.text("gridColour", "Grid colour", text(axes, "gridColour"));
        rows.thickness(
            "gridWidth",
            "Grid thickness",
            axes.get("gridWidth"),
            "Very thin",
        );
    }
}

/// A circle's radius, when its point can be moved to set it.
pub(super) fn circle_radius(model: &VectorModel, circle: &Value) -> Option<f64> {
    let places = model.resolve();
    let through = model.point(text(circle, "through"))?;
    let r = places
        .get(text(circle, "centre"))?
        .dist(*places.get(&through.id)?);
    (through.of.is_none() && r >= 1e-9).then_some(js_round(r * 1000.) / 1000.)
}

fn item_rows(rows: &mut Rows, item: &Value, model: &VectorModel, style: &VectorStyle) {
    match text(item, "kind") {
        "polygon" => {
            rows.stroke(item, "As in Style");
            rows.fill(item);
            rows.fold = Some("Dashes and opacity");
            rows.line_look(item, "solid");
            if !text(item, "fill").is_empty() {
                let opacity = number(item, "fillOpacity").unwrap_or(1.);
                rows.number("fillOpacity", "Fill opacity", opacity);
            }
        }
        "text" => {
            rows.text("text", "Text", text(item, "text"));
            rows.fold = Some("Size and colour");
            rows.text_look(item);
        }
        "axes" => axes_rows(rows, item),
        "right" => {
            rows.toggle("flip", "On the other side", on(item, "flip"));
            rows.stroke(item, "As in Style");
            rows.fold = Some("Dashes and opacity");
            rows.line_look(item, "solid");
        }
        "drop" => {
            let axes = [("x", "x axis"), ("y", "y axis"), ("both", "Both axes")];
            rows.choice("axis", "To the", options(&axes), text(item, "axis"));
            rows.stroke(item, "As in Style");
            rows.fold = Some("Dashes and opacity");
            rows.line_look(item, "dashed");
        }
        "angle" => {
            let label = item.get("label");
            rows.text("label", "Label", label.map_or("", |l| text(l, "text")));
            rows.number(
                "radius",
                "Radius (cm)",
                number(item, "radius").unwrap_or(0.6),
            );
            rows.toggle("double", "Double arc", on(item, "double"));
            rows.fold = Some("Arrow, line and label look");
            rows.toggle("arrow", "Arrow, for a turn", on(item, "arrow"));
            rows.stroke(item, "As in Style");
            rows.line_look(item, "solid");
            if let Some(label) = label {
                rows.text_look(label);
            }
        }
        "circle" => {
            if let Some(r) = circle_radius(model, item) {
                rows.number("radius", "Radius (cm)", r);
            }
            rows.stroke(item, "As in Style");
            rows.fill(item);
            rows.fold = Some("Dashes and opacity");
            rows.line_look(item, "solid");
            if !text(item, "fill").is_empty() {
                let opacity = number(item, "fillOpacity").unwrap_or(1.);
                rows.number("fillOpacity", "Fill opacity", opacity);
            }
        }
        "eqline" => {
            for key in ["a", "b", "c"] {
                rows.number(key, key, number(item, key).unwrap_or(0.));
            }
            rows.stroke(item, "As in Style");
            rows.label_main(item.get("label"), true);
            rows.fold = Some("Dashes, opacity and label look");
            rows.line_look(item, "solid");
            rows.label_look(item.get("label"), true);
        }
        _ => link_rows(rows, item, style),
    }
}

fn item_title(item: &Value, name: &dyn Fn(&str) -> String) -> String {
    let at = |key: &str| name(text(item, key));
    match text(item, "kind") {
        "polygon" => {
            let corners: String = list(item, "points")
                .iter()
                .filter_map(Value::as_str)
                .map(name)
                .collect();
            tf(Key::TitlePolygon, &[("corners", &corners)])
        }
        "text" => t(Key::Text).into(),
        "axes" => t(Key::Axes).into(),
        "right" => tf(Key::TitleRight, &[("at", &at("at"))]),
        "drop" => tf(Key::TitleDrop, &[("from", &at("from"))]),
        "angle" => {
            let angle = format!("{}{}{}", at("from"), at("at"), at("to"));
            tf(Key::TitleAngle, &[("angle", &angle)])
        }
        "circle" if text(item, "to").is_empty() => {
            tf(Key::TitleCircle, &[("centre", &at("centre"))])
        }
        "circle" => tf(Key::TitleArc, &[("centre", &at("centre"))]),
        "eqline" => t(Key::TitleEqLine).into(),
        kind => {
            let label = LINK_KINDS
                .iter()
                .find(|(k, _)| *k == kind)
                .map_or("Line", |k| k.1);
            format!("{} {}{}", words(label), at("a"), at("b"))
        }
    }
}

/// The value every one of these has (none, the Style's, when they differ).
fn common<'a>(things: &[&'a Value], key: &str) -> Option<&'a Value> {
    let first = things.first()?.get(key);
    things
        .iter()
        .all(|t| t.get(key) == first)
        .then_some(first)?
}

pub(super) fn inspector(drawing: &Drawing, selection: &[String]) -> Option<Inspector> {
    let model = super::model::normalised(drawing.model());
    let read = VectorModel::read(&model).ok()?;
    let style = read_style(drawing.style());
    let find = |key: &str, id: &str| list(&model, key).iter().find(|v| text(v, "id") == id);
    let mut rows = Rows::default();
    if let [id] = selection {
        if let Some((at, panel)) = list(&model, "panels")
            .iter()
            .enumerate()
            .find(|(_, p)| text(p, "id") == id)
        {
            rows.text("caption", "Caption", text(panel, "caption"));
            if at > 0 {
                rows.number("shift", "Shift (cm)", number(panel, "shift").unwrap_or(0.));
            }
            return Some(Inspector {
                title: tf(Key::TitlePanel, &[("n", &(at + 1))]),
                fields: rows.fields,
            });
        }
        if let Some(point) = find("points", id) {
            point_rows(&mut rows, point, &style);
            return Some(Inspector {
                title: tf(Key::TitlePoint, &[("name", &text(point, "name"))]),
                fields: rows.fields,
            });
        }
        let item = find("items", id)?;
        let name = |id: &str| {
            read.point(id)
                .map_or_else(|| "?".to_owned(), |p| p.name.clone())
        };
        item_rows(&mut rows, item, &read, &style);
        return Some(Inspector {
            title: item_title(item, &name),
            fields: rows.fields,
        });
    }
    // colour for all that take one, thickness for all lines
    let picked: Vec<&Value> = ["points", "items"]
        .iter()
        .flat_map(|key| list(&model, key))
        .filter(|v| selection.iter().any(|id| id == text(v, "id")))
        .collect();
    if picked.is_empty() {
        return None;
    }
    let colour = common(&picked, "colour").and_then(Value::as_str);
    rows.text("colour", "Colour", colour.unwrap_or(""));
    let lines: Vec<&Value> = picked
        .iter()
        .copied()
        .filter(|v| v.get("kind").is_some() && text(v, "kind") != "text")
        .collect();
    if !lines.is_empty() {
        rows.thickness("width", "Thickness", common(&lines, "width"), "As in Style");
    }
    Some(Inspector {
        title: tf(Key::TitleItems, &[("count", &picked.len())]),
        fields: rows.fields,
    })
}

/// Whether a selection has anything a turn or a mirror moves.
pub(super) fn arrangeable(model: &VectorModel, selection: &[String]) -> bool {
    movers_of(model, selection).any()
}

/// What an item is, for the commands a single selection offers.
pub(super) fn kind_of<'a>(model: &'a VectorModel, selection: &[String]) -> Option<&'a Item> {
    match selection {
        [id] => model.item(id),
        _ => None,
    }
}
