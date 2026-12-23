//! A tikz-cd picture read back onto the grid (N21). Each row is split at `\\`, each cell at `&`
//! outside braces and quotes, and each cell's `\arrow[…]` becomes an arrow to the cell its
//! direction letters name. What this build doesn't write itself (preamble lines, row options, a
//! hand-added modifier, another TikZ command in a cell) stays in the code as the difference from
//! the picture the drawing writes by itself (see `code::code_of`), so no typed line is lost.
//!
//! The syntax the picture shares with TeX is in `syntax`; one arrow's options in `options`.

mod options;
mod syntax;

use self::options::{Spec, read_options};
use self::syntax::{matching, split_rows, split_top, unbalanced, without_comments};
use super::code::{code, object_tex};
use super::model::{Arrow, Cell, Model, js_trim};
use crate::i18n::{t, words};
use crate::studio::{ParseError, Parsed};
use crate::studios::kit::handwork::{hand_edits, picture_of};
use crate::studios::kit::label_text;
use spectrum_ui::i18n::diagram::tikzcd::Key as K;
use std::collections::HashMap;
use std::ops::Range;

const BEGIN: &str = "\\begin{tikzcd}";
const END: &str = "\\end{tikzcd}";

/// One cell of the grid as read: its object and the arrows written in it.
struct ReadCell {
    row: i64,
    col: i64,
    text: String,
    arrows: Vec<Spec>,
}

/// A `\arrow[…]` in a cell: its options' span in the cell and where the command ends.
struct Command {
    options: Range<usize>,
    after: usize,
}

/// The picture's drawing, and the typed lines that aren't the drawing's own kept as raw blocks.
///
/// # Errors
/// The picture has no `tikzcd` environment, or a brace, option or quote isn't closed.
pub fn parse(picture: &str) -> Result<Parsed, ParseError> {
    let typed = picture_of(picture);
    let model = parse_model(&typed)?;
    let raw = hand_edits(&code(&model).body, &typed);
    Ok(Parsed {
        model: model.to_value(),
        style: None,
        raw,
    })
}

/// The picture's drawing alone, 2.8's model JSON ready to keep.
///
/// # Errors
/// The picture has no `tikzcd` environment, or a brace, option or quote isn't closed.
pub fn parse_model(picture: &str) -> Result<Model, ParseError> {
    let typed = picture_of(picture);
    if let Some((line, message)) = unbalanced(&typed) {
        return Err(ParseError::new(words::<K>(message)).at(line));
    }
    let (start, end) = environment(&typed)?;
    Ok(grid(&typed[start..end]))
}

/// Where the grid starts (after `\begin{tikzcd}` and its options) and ends.
fn environment(text: &str) -> Result<(usize, usize), ParseError> {
    let begin = text
        .find(BEGIN)
        .ok_or_else(|| ParseError::new(t(K::NeedsBegin)))?;
    let mut start = begin + BEGIN.len();
    let rest = &text[start..];
    start += rest.len() - rest.trim_start_matches([' ', '\t']).len();
    if text[start..].starts_with('[') {
        let close = matching(&text[start..], '[', ']')
            .ok_or_else(|| ParseError::new(t(K::OptionsOpen)).at(line_of(text, start)))?;
        start += close + 1;
    }
    let end = text[start..]
        .find(END)
        .map(|found| start + found)
        .ok_or_else(|| ParseError::new(t(K::NeedsEnd)).at(line_of(text, text.len())))?;
    Ok((start, end))
}

/// The 1-based line of a byte offset.
fn line_of(text: &str, index: usize) -> usize {
    text.get(..index).map_or(1, |before| {
        before.bytes().filter(|b| *b == b'\n').count() + 1
    })
}

/// The grid's cells and arrows, from the body between the environment's tags.
fn grid(body: &str) -> Model {
    let text = without_comments(body);
    let mut read: Vec<ReadCell> = Vec::new();
    for (row, line) in split_rows(&text).iter().enumerate() {
        for (col, content) in split_top(line, b'&').iter().enumerate() {
            let (object, arrows) = read_cell(content);
            if object.is_empty() && arrows.is_empty() {
                continue;
            }
            read.push(ReadCell {
                row: i64::try_from(row).unwrap_or(i64::MAX),
                col: i64::try_from(col).unwrap_or(i64::MAX),
                text: object,
                arrows,
            });
        }
    }
    // only an object is a cell: an arrow in an empty cell has nothing to leave from
    let mut cells: Vec<ReadCell> = read
        .into_iter()
        .filter(|cell| !cell.text.is_empty())
        .collect();
    let (Some(top), Some(left)) = (
        cells.iter().map(|cell| cell.row).min(),
        cells.iter().map(|cell| cell.col).min(),
    ) else {
        return Model::default();
    };
    for cell in &mut cells {
        cell.row -= top;
        cell.col -= left;
    }
    let at: HashMap<(i64, i64), usize> = cells
        .iter()
        .enumerate()
        .map(|(index, cell)| ((cell.row, cell.col), index))
        .collect();
    let ids: Vec<String> = (1..=cells.len()).map(|n| format!("c{n}")).collect();
    let mut arrows: Vec<Arrow> = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        for spec in &cell.arrows {
            let Some(target) = target_of(spec, cell) else {
                continue;
            };
            let Some(&to) = at.get(&target) else {
                continue;
            };
            let id = format!("a{}", arrows.len() + 1);
            arrows.push(spec.arrow(id, ids[index].clone(), ids[to].clone()));
        }
    }
    Model {
        cells: cells
            .into_iter()
            .zip(ids)
            .map(|(cell, id)| Cell {
                id,
                row: cell.row,
                col: cell.col,
                text: cell.text,
            })
            .collect(),
        arrows,
    }
}

/// The cell a spec's arrow goes to, in the grid's own coordinates.
fn target_of(spec: &Spec, cell: &ReadCell) -> Option<(i64, i64)> {
    if spec.loop_side.is_some() {
        return Some((cell.row, cell.col));
    }
    let (down, right) = spec.delta?;
    if down == 0 && right == 0 {
        return None;
    }
    Some((
        cell.row.saturating_add(down),
        cell.col.saturating_add(right),
    ))
}

/// A cell's object text and the `\arrow[…]` commands in it.
fn read_cell(text: &str) -> (String, Vec<Spec>) {
    let mut object = String::new();
    let mut specs = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        object.push_str(&rest[..at]);
        if let Some(command) = command_at(&rest[at..]) {
            let options = &rest[at + command.options.start..at + command.options.end];
            specs.push(read_options(options));
            rest = &rest[at + command.after..];
        } else {
            object.push('\\');
            rest = &rest[at + 1..];
        }
    }
    object.push_str(rest);
    (object_text(js_trim(&object)), specs)
}

/// An object as it was typed, without the braces [`object_tex`] put round it.
fn object_text(tex: &str) -> String {
    let inner = tex.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
    inner
        .map(label_text)
        .filter(|text| object_tex(text) == tex)
        .unwrap_or_else(|| label_text(tex))
}

/// An `\arrow` or `\ar` command at the start of `text`, with its bracket's span.
fn command_at(text: &str) -> Option<Command> {
    let name = if text.starts_with("\\arrow") {
        "\\arrow"
    } else if text.starts_with("\\ar") {
        "\\ar"
    } else {
        return None;
    };
    let mut i = name.len();
    if text[i..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
    {
        return None;
    }
    while text[i..].starts_with(' ') || text[i..].starts_with('\t') {
        i += 1;
    }
    if !text[i..].starts_with('[') {
        return None;
    }
    let close = matching(&text[i..], '[', ']')?;
    Some(Command {
        options: i + 1..i + close,
        after: i + close + 1,
    })
}
