//! tex2typst's `TypstWriter` (`typst-writer.ts`): tokens to text, then the floor/ceil/round passes.

use super::typst::{Env, SOFT_SPACE, TypstNode, TypstToken, TypstTokenType};
use super::{is_js_space, is_line_terminator};

pub(super) fn write(node: &TypstNode) -> Option<String> {
    let queue = node.serialize(&mut Env { depth: 0 })?;
    let mut buffer = flush(queue);
    for (open, close, name) in [
        ("floor.l", "floor.r", "floor"),
        ("ceil.l", "ceil.r", "ceil"),
        ("floor.l", "ceil.r", "round"),
    ] {
        buffer = smart_pass(&buffer, open, close, name);
    }
    Some(buffer.replace("& =", "&="))
}

fn flush(queue: Vec<TypstToken>) -> String {
    let newline = TypstToken::new(TypstTokenType::Symbol, "\n");
    // merge consecutive soft spaces
    let mut qu: Vec<TypstToken> = Vec::new();
    for token in queue.into_iter().filter(|t| !t.value.is_empty()) {
        if token == SOFT_SPACE && qu.last().is_some_and(|t| *t == SOFT_SPACE) {
            continue;
        }
        qu.push(token);
    }
    // soft spaces go at either end and next to a newline
    let dummy = TypstToken::new(TypstTokenType::Symbol, "");
    for i in 0..qu.len() {
        if qu.get(i) != Some(&SOFT_SPACE) {
            continue;
        }
        let prev = i.checked_sub(1).and_then(|p| qu.get(p));
        let next = qu.get(i + 1);
        let delete = prev.is_none_or(|p| p.ty == TypstTokenType::Space || *p == newline)
            || next.is_none_or(|n| *n == newline);
        if delete && let Some(slot) = qu.get_mut(i) {
            *slot = dummy.clone();
        }
    }
    qu.iter().map(TypstToken::to_js_string).collect()
}

/// `input.replace(/open\s*(.*?)\s*close/g, "name($1)")`, then `name()` → `name("")`.
fn smart_pass(input: &str, open: &str, close: &str, name: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(at) = rest.find(open) {
        let body = rest
            .get(at + open.len()..)
            .unwrap_or_default()
            .trim_start_matches(is_js_space);
        if let Some((group, after)) = lazy_group(body, close) {
            out.push_str(rest.get(..at).unwrap_or_default());
            out.push_str(name);
            out.push('(');
            out.push_str(group);
            out.push(')');
            rest = after;
        } else {
            // no match here: the regex moves on one character (`open` is ASCII)
            out.push_str(rest.get(..=at).unwrap_or_default());
            rest = rest.get(at + 1..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    out.replace(&format!("{name}()"), &format!("{name}(\"\")"))
}

/// `(.*?)\s*close`: the shortest group (no line terminators) followed by white space and `close`.
fn lazy_group<'a>(body: &'a str, close: &str) -> Option<(&'a str, &'a str)> {
    let mut ends = body
        .char_indices()
        .map(|(i, c)| (i, Some(c)))
        .chain([(body.len(), None)]);
    ends.find_map(|(k, c)| {
        let tail = body
            .get(k..)
            .unwrap_or_default()
            .trim_start_matches(is_js_space);
        if let Some(after) = tail.strip_prefix(close) {
            return Some(Some((body.get(..k).unwrap_or_default(), after)));
        }
        // the group can't take a line terminator (or run past the end)
        c.is_none_or(is_line_terminator).then_some(None)
    })?
}
