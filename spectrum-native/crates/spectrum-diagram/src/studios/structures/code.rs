//! The structure as plain TikZ (2.8's `structures/code.ts`): numeric coordinates in cm, its
//! styles and symbols defined in the picture's options (so nothing reaches the document's
//! preamble but tikz and two libraries), and a comment heading each part so the Code tab is easy
//! to edit. Nothing in it is newer than PGF 3.0 or uses calc.

use super::draw::{Fill, Ink, Item, Own, Scene, VIEWS, build_scene, read_style};
use super::looks::{DiagramLooks, changed_looks, read_looks};
use super::model::Model;
use super::solve::{Status, solve};
use super::symbols::{pic_definition, pic_name};
use crate::format::DiagramCode;
use crate::studio::ComposerDefaults;
use crate::studios::kit::{at, colour_option, escape_tex, num, tikz_colour, width_option};
use crate::units::maths_packages;
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

const fn ink_options(ink: Ink) -> &'static str {
    match ink {
        Ink::Member => "line width=1.2pt",
        Ink::Bar => "line width=0.9pt",
        Ink::Zero => "line width=0.9pt, dashed",
        Ink::Line | Ink::Axis => "line width=0.4pt",
        Ink::Load => "line width=0.6pt",
        Ink::Reaction | Ink::Force => "line width=0.8pt",
        Ink::Dimension => "line width=0.3pt",
        Ink::Cut => "line width=0.8pt, dashed",
        Ink::Faint => "line width=0.4pt, black!35",
        Ink::Chord => "line width=0.4pt, black!35, dashed",
    }
}

/// A fill's options: a force diagram's from the style, its opacity written only when it's less
/// than 1.
fn fill_options(fill: Fill, looks: &DiagramLooks) -> String {
    if fill == Fill::Load {
        return "fill=black!6".into();
    }
    let look = looks.get(fill.name());
    let opacity = if look.opacity < 1. {
        format!(", fill opacity={}", num(look.opacity))
    } else {
        String::new()
    };
    format!("fill={}{opacity}", tikz_colour(&look.fill))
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

/// A line's own colour and thickness, after its ink's so they win. `draw=`, not the bare colour,
/// which would fill a load's band with it too.
fn own_options(own: &Own) -> [String; 2] {
    [
        colour_option(own.colour.as_deref(), "draw"),
        width_option(own.width.as_ref()),
    ]
}

fn item_tikz(item: &Item) -> String {
    match item {
        Item::Line {
            pts,
            ink,
            closed,
            fill,
            arrow,
            controls,
            own,
            ..
        } => {
            let path = match controls {
                Some([c1, c2]) if pts.len() >= 2 => format!(
                    "{} .. controls {} and {} .. {}",
                    at(pts[0]),
                    at(*c1),
                    at(*c2),
                    at(pts[1])
                ),
                _ => format!(
                    "{}{}",
                    pts.iter().map(|p| at(*p)).collect::<Vec<_>>().join(" -- "),
                    if *closed { " -- cycle" } else { "" }
                ),
            };
            let [colour, width] = own_options(own);
            let options = [
                format!("struct {}", ink.name()),
                fill.map_or_else(String::new, |f| format!("struct {} fill", f.name())),
                arrow.unwrap_or_default().to_owned(),
                colour,
                width,
            ];
            format!("\\draw{} {path};", bracket(&options))
        }
        Item::Arc {
            c,
            r,
            from,
            to,
            ink,
            own,
            ..
        } => {
            let t = (from * PI) / 180.;
            let start = crate::studios::kit::P::new(c.x + r * t.cos(), c.y + r * t.sin());
            let [colour, width] = own_options(own);
            let options = [format!("struct {}", ink.name()), "->".into(), colour, width];
            format!(
                "\\draw{} {} arc[start angle={}, end angle={}, radius={}];",
                bracket(&options),
                at(start),
                num(*from),
                num(*to),
                num(*r)
            )
        }
        Item::Pic {
            name,
            at: place,
            rotate,
            colour,
            ..
        } => {
            let turn = if *rotate == 0. || rotate.is_nan() {
                String::new()
            } else {
                format!("rotate={}", num(*rotate))
            };
            format!(
                "\\pic{} at {} {{{}}};",
                bracket(&[turn, colour_option(colour.as_deref(), "color")]),
                at(*place),
                pic_name(name)
            )
        }
        Item::Text { label, colour, .. } => {
            let anchor = if label.anchor.name() == "center" {
                String::new()
            } else {
                format!("anchor={}", label.anchor.name())
            };
            format!(
                "\\node{} at {} {{{}}};",
                bracket(&[anchor, colour_option(colour.as_deref(), "color")]),
                at(label.at),
                // ponytail: the 2.8 fixture ("loads of every kind") has a bare % here, so % still
                // needs its backslash typed; `label_tex` once that expectation is settled
                escape_tex(&label.tex, "&#")
            )
        }
        Item::Dot { at: place, r, open } => format!(
            "\\draw[{}] {} circle ({});",
            if *open { "fill=white" } else { "fill" },
            at(*place),
            num(*r)
        ),
    }
}

fn unique<T: PartialEq>(all: impl Iterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for value in all {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

/// A scene as a tikzpicture: the styles and the pics it uses in the options, then each block
/// under its comment. Gives the body and the scene's texts.
pub(crate) fn scene_tikz(
    scene: &Scene,
    heading: &str,
    looks: &DiagramLooks,
) -> (String, Vec<String>) {
    let items = || scene.blocks.iter().flat_map(|b| &b.items);
    let inks = unique(items().filter_map(|i| match i {
        Item::Line { ink, .. } | Item::Arc { ink, .. } => Some(*ink),
        _ => None,
    }));
    let fills = unique(items().filter_map(|i| match i {
        Item::Line { fill, .. } => *fill,
        _ => None,
    }));
    let mut pics = unique(items().filter_map(|i| match i {
        Item::Pic { name, .. } => Some(name.as_str()),
        _ => None,
    }));
    pics.sort_unstable();
    let mut options = vec![
        ">={Stealth[length=1.8mm]}".to_owned(),
        "font=\\footnotesize".to_owned(),
    ];
    options.extend(
        inks.iter()
            .map(|ink| format!("struct {}/.style={{{}}}", ink.name(), ink_options(*ink))),
    );
    options.extend(fills.iter().map(|fill| {
        format!(
            "struct {} fill/.style={{{}}}",
            fill.name(),
            fill_options(*fill, looks)
        )
    }));
    options.extend(pics.iter().map(|name| pic_definition(name)));
    let mut lines = vec![format!("% {heading}"), "\\begin{tikzpicture}[".to_owned()];
    let last = options.len() - 1;
    lines.extend(
        options
            .iter()
            .enumerate()
            .map(|(i, o)| format!("  {o}{}", if i < last { "," } else { "" })),
    );
    lines.push("]".to_owned());
    if let Some(message) = scene.message.as_ref().filter(|m| !m.is_empty()) {
        lines.push(format!("% {message}"));
    }
    for block in &scene.blocks {
        lines.push(format!("% {}", block.title));
        let body = block.items.iter().map(item_tikz);
        match block.shift.filter(|s| s.x != 0. || s.y != 0.) {
            Some(shift) => {
                lines.push(format!("\\begin{{scope}}[shift={{{}}}]", at(shift)));
                lines.extend(body);
                lines.push("\\end{scope}".to_owned());
            }
            None => lines.extend(body),
        }
    }
    lines.push("\\end{tikzpicture}".to_owned());
    lines.push(String::new());
    let texts = items()
        .filter_map(|i| match i {
            Item::Text { label, .. } => Some(label.tex.clone()),
            _ => None,
        })
        .collect();
    (lines.join("\n"), texts)
}

pub(crate) fn structure_code(raw: &Value, raw_style: &Map<String, Value>) -> DiagramCode {
    let model = Model::read(raw);
    let style = read_style(raw_style);
    let solution = solve(&model);
    let scene = build_scene(&model, &solution, &style, false);
    let view = VIEWS
        .iter()
        .find(|(v, _)| *v == style.view)
        .map_or("", |(_, name)| name);
    let status = match &solution.status {
        Status::Empty(_) => String::new(),
        status => format!(": {}", status.text()),
    };
    let heading = format!("Structure, {}{status}", view.to_lowercase());
    let (body, texts) = scene_tikz(&scene, &heading, &style.diagrams);
    let mut packages = vec!["tikz".to_owned()];
    for package in maths_packages(&texts)
        .into_iter()
        .chain(scene.siunitx.then(|| "siunitx".to_owned()))
    {
        if !packages.contains(&package) {
            packages.push(package);
        }
    }
    DiagramCode {
        body,
        packages,
        libraries: vec!["arrows.meta".to_owned(), "babel".to_owned()],
    }
}

/// A new drawing's style: the bending moment convention, siunitx and the force diagrams from
/// Settings › Diagram composer, kept with the drawing. The diagrams are kept only where they
/// differ from the defaults. A truss (a starter's) opens on its member forces, wide enough for a
/// label on each.
pub(crate) fn structure_style(defaults: &ComposerDefaults, raw: &Value) -> Map<String, Value> {
    let diagrams = changed_looks(&read_looks(Some(&defaults.diagrams)));
    let model = Model::read(raw);
    let truss = model.members().next().is_some() && model.members().all(|m| m.bar);
    let mut style = Map::new();
    style.insert(
        "view".into(),
        json!(if truss { "forces" } else { "diagrams" }),
    );
    if truss {
        style.insert("width".into(), json!(14));
    }
    style.insert("moments".into(), json!(defaults.moments));
    style.insert("siUnits".into(), json!(defaults.si_units));
    if !diagrams.is_empty() {
        style.insert("diagrams".into(), Value::Object(diagrams));
    }
    style
}
