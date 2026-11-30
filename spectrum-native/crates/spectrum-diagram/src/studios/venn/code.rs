//! The Venn diagram's TikZ, written as 2.8's `vennCode` writes it: each shaded region as one
//! `\fill` of the arcs round it (the outside as the frame with the sets cut out), the circles, the
//! frame of the universal set, the sets' names and the universal set's in its corner, then each
//! region's count where it has the most room.

use super::geometry::{
    Circle, Frame, PlacedName, SIZE, circles_of, frame_of, label_point, loop_path, mask_of,
    names_of, region_loops,
};
use super::model::{REGIONS, Values};
use crate::format::{DiagramCode, Drawing};
use crate::studios::kit::labels::{Anchor, Label, LabelBox, text_box};
use crate::studios::kit::{P, escape_tex, num};
use crate::units::maths_packages;

/// The set names as TikZ text, trimmed and escaped as 2.8 escapes them, one for each circle.
fn names(values: &Values, count: usize) -> Vec<String> {
    [values.a.as_str(), values.b.as_str(), values.c.as_str()]
        .into_iter()
        .take(count)
        .map(|text| escape_tex(text.trim(), "%"))
        .collect()
}

/// The drawing's circles, their names and the names as placed.
fn circles_and_names(values: &Values) -> (Vec<Circle>, Vec<String>, Vec<PlacedName>) {
    let circles = circles_of(values.sets());
    let names = names(values, circles.len());
    let placed = names_of(&circles, &names);
    (circles, names, placed)
}

/// The frame round the drawing with its sets' names in it.
pub(crate) fn frame(values: &Values) -> Frame {
    let (circles, _, placed) = circles_and_names(values);
    let boxes: Vec<LabelBox> = placed.iter().map(|name| name.bounds).collect();
    frame_of(&circles, &boxes)
}

/// The drawing as TikZ, with the packages its labels' maths needs.
pub(crate) fn code(values: &Values) -> DiagramCode {
    let (circles, names, placed) = circles_and_names(values);
    let frame = {
        let boxes: Vec<LabelBox> = placed.iter().map(|name| name.bounds).collect();
        frame_of(&circles, &boxes)
    };
    let universe = values.universe;
    let u = escape_tex(values.u.trim(), "%");
    // the universal set's name in the frame's corner, which the outside's text keeps clear of too
    let u_box = text_box(&Label {
        at: P::new(frame.x0 / SIZE, frame.y1 / SIZE),
        tex: u.clone(),
        anchor: Anchor::NorthWest,
        around: None,
        optional: false,
    });
    let u_box = LabelBox {
        x0: u_box.x0 * SIZE,
        x1: u_box.x1 * SIZE,
        y0: u_box.y0 * SIZE,
        y1: u_box.y1 * SIZE,
    };
    let mut boxes: Vec<LabelBox> = placed.iter().map(|name| name.bounds).collect();
    if universe && !u.is_empty() {
        boxes.push(u_box);
    }
    let frame_at = format!(
        "({},{}) rectangle ({},{})",
        num(frame.x0),
        num(frame.y0),
        num(frame.x1),
        num(frame.y1)
    );
    let regions: Vec<u32> = REGIONS
        .iter()
        .map(|(mask, _)| *mask)
        .filter(|mask| values.has_region(*mask))
        .collect();

    let mut lines = vec!["\\begin{tikzpicture}".to_owned()];
    for mask in &regions {
        if !values.shaded(*mask) {
            continue;
        }
        let paths: Vec<String> = region_loops(&circles, *mask)
            .iter()
            .map(|loops| loop_path(&circles, loops))
            .collect();
        let fill = &values.shade;
        // outside: the frame with the sets cut out of it
        if *mask == 0 {
            lines.push(format!(
                "\\fill[{fill}, even odd rule] {frame_at} {};",
                paths.join(" ")
            ));
        } else {
            lines.push(format!("\\fill[{fill}] {};", paths.join(" ")));
        }
    }
    for c in &circles {
        lines.push(format!(
            "\\draw ({},{}) circle[radius={}];",
            num(c.x),
            num(c.y),
            num(c.r)
        ));
    }
    if universe {
        lines.push(format!("\\draw {frame_at};"));
    }
    for name in &placed {
        lines.push(format!(
            "\\node[anchor={}] at ({},{}) {{{}}};",
            name.anchor.name(),
            num(name.at.x),
            num(name.at.y),
            name.tex
        ));
    }
    if universe && !u.is_empty() {
        lines.push(format!(
            "\\node[anchor=north west] at ({},{}) {{{u}}};",
            num(frame.x0),
            num(frame.y1)
        ));
    }
    for mask in &regions {
        let text = escape_tex(values.text(*mask).trim(), "%");
        if text.is_empty() {
            continue;
        }
        let at = label_point(&circles, *mask, frame, &boxes);
        lines.push(format!(
            "\\node at ({},{}) {{{text}}};",
            num(at.x),
            num(at.y)
        ));
    }
    lines.push("\\end{tikzpicture}".to_owned());
    lines.push(String::new());

    let mut all: Vec<String> = names;
    all.push(values.u.clone());
    all.extend(regions.iter().map(|mask| values.text(*mask).to_owned()));
    let mut packages = vec!["tikz".to_owned()];
    packages.extend(maths_packages(&all));
    DiagramCode {
        body: lines.join("\n"),
        packages,
        libraries: Vec::new(),
    }
}

/// The region a click at `p` lands in, when the drawing has it: the outside only inside the frame.
pub(crate) fn region_at(values: &Values, p: P) -> Option<u32> {
    let circles = circles_of(values.sets());
    let mask = mask_of(&circles, p);
    if !values.has_region(mask) {
        return None;
    }
    if mask != 0 {
        return Some(mask);
    }
    let frame = frame(values);
    (frame.x0 <= p.x && p.x <= frame.x1 && frame.y0 <= p.y && p.y <= frame.y1).then_some(0)
}

/// Shades the region a click at `p` lands in, or lifts its shading, as the canvas's click on a
/// region does; the mask it changed.
pub(crate) fn toggle_region_at(values: &mut Values, p: P) -> Option<u32> {
    let mask = region_at(values, p)?;
    values.set_shaded(mask, !values.shaded(mask));
    Some(mask)
}

/// A drawing of the form, for a studio that hands one here: `{ preset: "venn", values }`.
pub(crate) fn empty_model() -> serde_json::Value {
    Values::default().model()
}

/// Whether a drawing is this form's.
pub(crate) fn draws(drawing: &Drawing) -> bool {
    drawing.mode() == "form"
        && drawing
            .model()
            .get("preset")
            .and_then(serde_json::Value::as_str)
            == Some("venn")
}
