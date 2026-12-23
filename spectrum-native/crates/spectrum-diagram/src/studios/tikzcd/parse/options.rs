//! One `\arrow[…]`'s options: its direction letters, kind, shift, bend, loop's side, label and
//! flags, read the way tikz-cd takes them.

use super::super::model::{Arrow, Bend, Kind, Loop, Shift, js_trim};
use super::syntax::{matching, split_top};
use crate::studios::kit::label_text;

/// One `\arrow[…]` as read, before its ends are known.
#[derive(Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag for each of tikz-cd's arrow options"
)]
pub(super) struct Spec {
    pub(super) delta: Option<(i64, i64)>,
    pub(super) loop_side: Option<Loop>,
    kind: Option<Kind>,
    shift: Option<Shift>,
    bend: Option<Bend>,
    label: Option<String>,
    swap: bool,
    hook: bool,
    two_heads: bool,
    dashed: bool,
    dotted: bool,
}

impl Spec {
    /// The arrow this spec writes between two cells, ids and ends already known.
    pub(super) fn arrow(&self, id: String, from: String, to: String) -> Arrow {
        let loop_side = if from == to {
            self.loop_side.filter(|side| *side != Loop::Above)
        } else {
            None
        };
        Arrow {
            label: self.label.clone(),
            swap: self.swap,
            hook: self.hook,
            two_heads: self.two_heads,
            dashed: self.dashed,
            dotted: self.dotted,
            kind: self.kind,
            shift: self.shift,
            loop_side,
            bend: self.bend,
            ..Arrow::new(id, from, to)
        }
    }
}

/// One arrow's options, comma by comma.
pub(super) fn read_options(text: &str) -> Spec {
    let mut spec = Spec::default();
    for option in split_top(text, b',') {
        apply(&mut spec, js_trim(option));
    }
    spec
}

/// What one option says: a direction, a kind, a shift, a bend, a loop's side, a label or a flag.
fn apply(spec: &mut Spec, option: &str) {
    if option.is_empty() {
        return;
    }
    if let Some(delta) = direction_delta(option) {
        spec.delta = Some(delta);
    } else if let Some(name) = option.strip_prefix("loop ") {
        if let Some(side) = Loop::from_name(js_trim(name)) {
            spec.loop_side = Some(side);
        }
    } else if let Some(kind) = Kind::from_name(option) {
        spec.kind = Some(kind);
    } else if option == "hook" || option == "hookrightarrow" {
        // tikz-cd names the hook both ways
        spec.hook = true;
    } else if option == "two heads" {
        spec.two_heads = true;
    } else if option == "dashed" {
        spec.dashed = true;
    } else if option == "dotted" {
        spec.dotted = true;
    } else if option == "swap" {
        spec.swap = true;
    } else if let Some(name) = option.strip_prefix("shift ") {
        if let Some(shift) = Shift::from_name(js_trim(name)) {
            spec.shift = Some(shift);
        }
    } else if let Some(name) = option.strip_prefix("bend ") {
        let name = name.split_once('=').map_or(name, |(name, _)| name);
        if let Some(bend) = Bend::from_name(js_trim(name)) {
            spec.bend = Some(bend);
        }
    } else if let Some((label, swap)) = label_of(option) {
        if spec.label.is_none() {
            spec.label = label;
        }
        spec.swap |= swap;
    }
}

/// A quoted label (`"f"`, `"f"'`, `"{p, q}"`), `description={f}` or a bare `{f}`.
fn label_of(option: &str) -> Option<(Option<String>, bool)> {
    if let Some(rest) = option.strip_prefix('"') {
        let (label, after) = quoted(rest)?;
        return Some((stored_label(label), swapped(after)));
    }
    if let Some(rest) = option.strip_prefix("description=") {
        let (label, after) = braced(js_trim(rest))?;
        return Some((stored_label(label), swapped(after)));
    }
    // tikz-cd's own shorthand: the label in braces, no quotes
    let (label, after) = braced(option)?;
    Some((stored_label(label), swapped(after)))
}

/// A quoted label's text and what follows its closing quote.
fn quoted(rest: &str) -> Option<(&str, &str)> {
    if rest.starts_with('{') {
        let close = matching(rest, '{', '}')?;
        let after = rest[close + 1..].strip_prefix('"')?;
        return Some((&rest[1..close], after));
    }
    let mut escaped = false;
    for (i, c) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' => return Some((&rest[..i], &rest[i + 1..])),
            _ => {}
        }
    }
    None
}

/// A braced group's text and what follows it.
fn braced(rest: &str) -> Option<(&str, &str)> {
    if !rest.starts_with('{') {
        return None;
    }
    let close = matching(rest, '{', '}')?;
    Some((&rest[1..close], &rest[close + 1..]))
}

/// A label as the model keeps it: trimmed, and nothing at all when it's only spacing.
fn stored_label(label: &str) -> Option<String> {
    let label = js_trim(label);
    (!label.is_empty()).then(|| label_text(label))
}

/// Whether a label's modifiers put it on the arrow's other side (`'` or `swap`).
fn swapped(after: &str) -> bool {
    after.contains('\'') || after.split_whitespace().any(|word| word == "swap")
}

/// tikz-cd's direction letters as a cell offset: down the rows, right along them.
fn direction_delta(option: &str) -> Option<(i64, i64)> {
    if option.is_empty() {
        return None;
    }
    let mut delta = (0i64, 0i64);
    for c in option.chars() {
        match c {
            'r' => delta.1 += 1,
            'l' => delta.1 -= 1,
            'd' => delta.0 += 1,
            'u' => delta.0 -= 1,
            _ => return None,
        }
    }
    Some(delta)
}
