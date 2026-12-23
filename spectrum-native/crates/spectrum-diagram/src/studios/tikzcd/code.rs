//! The drawing as tikz-cd (2.8's `modes/tikzcd/code.ts`): one line a grid row, `&` between
//! objects, and each object's arrows after it. Nothing here is newer than 2.5's arrow kinds,
//! shifts and loops, with 3.0's dotted and bowed arrows added.
//!
//! `code_of` puts back the lines `super::parse` kept, so a typed picture is never quietly
//! rewritten: the drawing's own grid, with whatever was typed around or instead of it.

use super::model::{Arrow, Cell, Loop, Model, direction, js_trim};
use crate::format::DiagramCode;
use crate::studio::RawBlock;
use crate::studios::kit::handwork::with_hand_edits;
use crate::studios::kit::label_tex;
use crate::units::maths_packages;

/// TeX with rows or columns of its own (a small matrix), which the grid would take for its own.
fn has_cells(text: &str) -> bool {
    text.contains("\\begin{") && (text.contains('&') || text.contains("\\\\"))
}

/// An object as its cell has it: in braces where tikz-cd would read its start as options
/// (`[X,Y]` after `\\` or `&`, `|G|`) or what is in it as cells.
pub(super) fn object_tex(text: &str) -> String {
    let tex = label_tex(text);
    // `|[draw]| A` is a cell's options typed on purpose
    let options = tex.starts_with(['[', '|']) && !tex.starts_with("|[");
    if options || has_cells(&tex) {
        format!("{{{tex}}}")
    } else {
        tex
    }
}

/// A label with these in it goes in braces, so tikz-cd doesn't read them as its own.
fn quoted(label: &str) -> String {
    if label.chars().any(|c| matches!(c, '"' | ',' | '=' | ']')) || has_cells(label) {
        format!("\"{{{label}}}\"")
    } else {
        format!("\"{label}\"")
    }
}

/// One arrow with its options in 2.8's order: the direction (or loop), kind, shift, label,
/// hook, two heads, dashes, then 3.0's dotted and bend.
fn arrow_code(arrow: &Arrow, from: &Cell, to: &Cell) -> String {
    let label = arrow
        .label
        .as_deref()
        .map(js_trim)
        .filter(|label| !label.is_empty());
    let mut options: Vec<String> = Vec::with_capacity(8);
    if arrow.from == arrow.to {
        let side = arrow.loop_side.unwrap_or(Loop::Above);
        options.push(format!("loop {}", side.name()));
    } else {
        options.push(direction(from, to));
    }
    if let Some(kind) = arrow.kind {
        options.push(kind.name().to_owned());
    }
    if let Some(shift) = arrow.shift {
        options.push(format!("shift {}", shift.name()));
    }
    if let Some(label) = label {
        let swap = if arrow.swap { "'" } else { "" };
        options.push(format!("{}{swap}", quoted(&label_tex(label))));
    }
    if arrow.hook {
        options.push("hook".to_owned());
    }
    if arrow.two_heads {
        options.push("two heads".to_owned());
    }
    if arrow.dashed {
        options.push("dashed".to_owned());
    }
    if arrow.dotted {
        options.push("dotted".to_owned());
    }
    if let Some(bend) = arrow.bend {
        options.push(format!("bend {}", bend.name()));
    }
    format!("\\arrow[{}]", options.join(", "))
}

/// One cell as code: its object, then the arrows that leave it. Empty cells are left out.
fn entry(model: &Model, row: i64, col: i64) -> String {
    let Some(cell) = model.cell_at(row, col) else {
        return String::new();
    };
    let mut parts: Vec<String> = Vec::new();
    let text = js_trim(&cell.text);
    if !text.is_empty() {
        parts.push(object_tex(text));
    }
    for arrow in &model.arrows {
        if arrow.from != cell.id {
            continue;
        }
        // 2.8's Map keeps the last cell for an id that repeats
        let Some(to) = model.cells.iter().rev().find(|other| other.id == arrow.to) else {
            continue;
        };
        parts.push(arrow_code(arrow, cell, to));
    }
    parts.join(" ")
}

/// The drawing as tikz-cd code, with the packages its texts need (2.8's `cdCode`).
pub fn code(model: &Model) -> DiagramCode {
    let mut lines: Vec<String> = Vec::new();
    if let (Some(top), Some(bottom), Some(left), Some(right)) = (
        model.cells.iter().map(|cell| cell.row).min(),
        model.cells.iter().map(|cell| cell.row).max(),
        model.cells.iter().map(|cell| cell.col).min(),
        model.cells.iter().map(|cell| cell.col).max(),
    ) {
        for row in top..=bottom {
            let mut entries: Vec<String> =
                (left..=right).map(|col| entry(model, row, col)).collect();
            // empty cells at the end of a row are left out
            while entries.last().is_some_and(String::is_empty) {
                entries.pop();
            }
            lines.push(entries.join(" & "));
        }
    }
    let mut picture = vec!["\\begin{tikzcd}".to_owned()];
    let grid = lines.join(" \\\\\n");
    if !grid.is_empty() {
        picture.push(grid);
    }
    picture.push("\\end{tikzcd}".to_owned());
    let mut body = picture.join("\n");
    body.push('\n');
    let texts: Vec<&str> = model
        .cells
        .iter()
        .map(|cell| cell.text.as_str())
        .chain(
            model
                .arrows
                .iter()
                .map(|arrow| arrow.label.as_deref().unwrap_or("")),
        )
        .collect();
    let mut packages = vec!["tikz-cd".to_owned()];
    packages.extend(maths_packages(&texts));
    DiagramCode {
        body,
        packages,
        libraries: Vec::new(),
    }
}

/// The drawing's code, with the lines `super::parse` kept put back at their anchors: the typed
/// picture exactly, and the drawing's own grid wherever it has changed since.
pub fn code_of(model: &Model, raw: &[RawBlock]) -> DiagramCode {
    let mut drawn = code(model);
    drawn.body = with_hand_edits(&drawn.body, raw);
    drawn
}
