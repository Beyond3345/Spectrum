//! The house pseudocode (Input and Output lines, then a numbered list indented with `#h`) as
//! algpseudocode statements, each block's end put back where the indentation steps out of it. Any
//! other list is read as lines too.

use std::sync::LazyLock;

use regex::Regex;

use super::emit::{PieceOf, line_end, line_piece};
use super::facts::{Facts, is_statement, package_of};
use super::jsre::re;
use super::state::{AlgLine, Ctx, Kind, State};
use crate::js::{round, trim};
use crate::typst_read::{CallArg, Node, SyntaxKind, call_of, find_all, markup_of, parse_typst};

/// A line that opens or goes on with a block: its pattern, its algpseudocode command, and the
/// block it opens.
struct Opener {
    pattern: Regex,
    command: &'static str,
    block: Option<&'static str>,
}

// the house pseudocode's keywords, and the algpseudocode command each line starts with
static OPENERS: LazyLock<Vec<Opener>> = LazyLock::new(|| {
    [
        (
            r"^\*else if\*\s*([\s\S]*?)\s*\*then\*\s*$",
            "ElsIf",
            Some("If"),
        ),
        (r"^\*if\*\s*([\s\S]*?)\s*\*then\*\s*$", "If", Some("If")),
        (r"^\*else\*\s*$", "Else", Some("If")),
        (
            r"^\*while\*\s*([\s\S]*?)\s*\*do\*\s*$",
            "While",
            Some("While"),
        ),
        (
            r"^\*for (?:all|each)\*\s*([\s\S]*?)\s*\*do\*\s*$",
            "ForAll",
            Some("For"),
        ),
        (r"^\*for\*\s*([\s\S]*?)\s*\*do\*\s*$", "For", Some("For")),
        (r"^\*repeat\*\s*$", "Repeat", Some("Repeat")),
        (r"^\*until\*\s*([\s\S]*?)\s*$", "Until", None),
        (r"^\*loop\*\s*$", "Loop", Some("Loop")),
        (
            r"^\*function\*\s*#smallcaps\[([^\]]*)\];?\(([\s\S]*)\)\s*$",
            "Function",
            Some("Function"),
        ),
        (
            r"^\*procedure\*\s*#smallcaps\[([^\]]*)\];?\(([\s\S]*)\)\s*$",
            "Procedure",
            Some("Procedure"),
        ),
    ]
    .into_iter()
    .map(|(pattern, command, block)| Opener {
        pattern: re(pattern),
        command,
        block,
    })
    .collect()
});

static LINE_FOLD: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\n\s*"));
static IN_OUT: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\*(Input|Output):\*\s*([\s\S]*?)\s*(?:\\)?$"));
static INDENTED: LazyLock<Regex> =
    LazyLock::new(|| re(r"^((?:#h\(\s*\d*\.?\d+em\s*\)\s*)*)([\s\S]*)$"));
static INDENT: LazyLock<Regex> = LazyLock::new(|| re(r"#h\(\s*(\d*\.?\d+)em\s*\)"));
static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| re(r"\s*#h\(1fr\)\s*\$triangle\.r\$\s*([\s\S]*)$"));
static END: LazyLock<Regex> = LazyLock::new(|| re(r"^\*end(?:\s+\w+)?\*\s*$"));
static RETURN: LazyLock<Regex> = LazyLock::new(|| re(r"^\*return\*\s*([\s\S]*)$"));

/// A line of pseudocode as written: how deep its list is nested, and its text.
struct Line {
    depth: usize,
    text: String,
    /// It is an item of a list, not text beside one.
    item: bool,
}

/// The pseudocode's lines: each item of a list a line, one level deeper for each list it is
/// nested in, and the text beside the lists as it breaks.
fn lines_of(nodes: &[Node], depth: usize, item: bool, out: &mut Vec<Line>) {
    let mut text = String::new();
    let flush = |text: &mut String, out: &mut Vec<Line>| {
        let line = trim(&LINE_FOLD.replace_all(text, " ")).to_owned();
        if !line.is_empty() {
            out.push(Line {
                depth,
                text: line,
                item,
            });
        }
        text.clear();
    };
    let within = if item { depth + 1 } else { depth };
    let mut k = 0;
    while k < nodes.len() {
        let n = &nodes[k];
        k += 1;
        if is_item(n) {
            flush(&mut text, out);
            let body = n.children.iter().rfind(|c| c.is(SyntaxKind::Markup));
            lines_of(body.map_or(&[], |m| &m.children), within, true, out);
            continue;
        }
        let hashed = nodes.get(k).filter(|_| n.is(SyntaxKind::Hash));
        if hashed.is_some_and(|h| is_statement(h.kind)) {
            k += 1;
            continue;
        }
        if let Some(call) = hashed.and_then(|h| call_of(Some(h))) {
            let contents: Vec<&[Node]> = call
                .args
                .iter()
                .filter(|a| a.name.is_none())
                .filter_map(|a| a.value)
                .chain(call.bodies.iter().copied())
                .filter_map(|v| markup_of(Some(v)))
                .map(|m| m.children.as_slice())
                .collect();
            // #enum[a][b], each of its contents an item
            let list = matches!(call.name.as_deref(), Some("enum" | "list"));
            if list || contents.iter().any(|c| c.iter().any(is_item)) {
                flush(&mut text, out);
                for content in contents {
                    lines_of(content, within, list, out);
                }
                k += 1;
                continue;
            }
        }
        // an item's own text runs on over its lines
        if !item && line_end(n) {
            flush(&mut text, out);
        } else {
            text.push_str(n.text());
        }
    }
    flush(&mut text, out);
}

fn is_item(node: &Node) -> bool {
    matches!(
        node.kind,
        SyntaxKind::EnumItem | SyntaxKind::ListItem | SyntaxKind::TermItem
    )
}

/// Whether the figure's pseudocode is lines Spectrum can read: not a package's or a drawing.
fn is_lines(body: &Node, facts: &Facts) -> bool {
    find_all(body, &mut |n, _| {
        n.is(SyntaxKind::Raw) && n.text().contains('\n')
            || call_of(Some(n)).is_some_and(|c| {
                let name = c.name.as_deref();
                // an item that isn't in brackets, as enum.item(3)[…] is
                let other = |a: &CallArg<'_>| a.name.is_none() && markup_of(a.value).is_none();
                package_of(name, facts).is_some()
                    || (matches!(name, Some("enum" | "list")) && c.args.iter().any(other))
                    || matches!(name, Some("image" | "table" | "grid" | "stack" | "figure"))
            })
    })
    .is_empty()
}

/// The blocks opened at this level or deeper end here.
fn close(level: usize, open: &mut Vec<(&'static str, usize)>, lines: &mut Vec<AlgLine>) {
    while let Some((kind, at)) = open.pop_if(|(_, at)| *at >= level) {
        lines.push(AlgLine {
            command: format!("End{kind}"),
            level: at,
            ..AlgLine::default()
        });
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an indent of a few ems, never negative"
)]
fn level_of(indents: &str) -> usize {
    let ems: f64 = INDENT
        .captures_iter(indents)
        .map(|m| m[1].parse::<f64>().unwrap_or(0.0))
        .sum();
    round(ems / 1.5) as usize
}

/// Pseudocode as algpseudocode statements, the house's keywords as its commands and any other line
/// a `\\State`; None when it isn't lines Spectrum can read, which Typst then draws.
pub(crate) fn algorithm_record(
    body: &Node,
    caption: Option<usize>,
    placement: &str,
    st: &mut State,
    ctx: &mut Ctx,
) -> Option<Kind> {
    if !is_lines(body, &ctx.facts) {
        return None;
    }
    let around = call_of(Some(body))
        .filter(|c| matches!(c.name.as_deref(), Some("align" | "block" | "enum" | "list")));
    let mut written = Vec::new();
    match (markup_of(Some(body)), around) {
        (Some(markup), _) => lines_of(&markup.children, 0, false, &mut written),
        // read as if in brackets
        (None, Some(call)) => {
            let markup = parse_typst(&format!("#{}", call.node.text()));
            lines_of(&markup.children, 0, false, &mut written);
        }
        (None, None) => {}
    }
    if written.is_empty() {
        return None;
    }
    ctx.used.add("algorithm");
    let mut plain = false;
    let mut lines: Vec<AlgLine> = Vec::new();
    let mut open: Vec<(&'static str, usize)> = Vec::new();
    for line in written {
        if let Some(io) = IN_OUT.captures(&line.text) {
            lines.push(AlgLine {
                command: if &io[1] == "Input" {
                    "Require"
                } else {
                    "Ensure"
                }
                .to_owned(),
                text: Some(line_piece(st, ctx, PieceOf::Text(&io[2]))),
                ..AlgLine::default()
            });
            continue;
        }
        plain |= !line.item;
        let indented = INDENTED.captures(&line.text);
        let (indents, mut text) = indented.as_ref().map_or(("", line.text.as_str()), |m| {
            (
                m.get(1).map_or("", |g| g.as_str()),
                m.get(2).map_or("", |g| g.as_str()),
            )
        });
        let level = line.depth + level_of(indents);
        // a comment at the end of the line
        let mut comment = None;
        if let Some(c) = COMMENT.captures(text) {
            comment = Some(line_piece(st, ctx, PieceOf::Text(&c[1])));
            text = &text[..c.get(0).map_or(text.len(), |m| m.start())];
        }
        // an end written out (*end if*) closes its block, as the indentation would have
        if END.is_match(text) {
            close(level, &mut open, &mut lines);
            continue;
        }
        let opener = OPENERS.iter().find(|o| o.pattern.is_match(text));
        let name = opener.map(|o| o.command);
        if matches!(name, Some("Else" | "ElsIf" | "Until")) {
            close(level + 1, &mut open, &mut lines);
        } else {
            close(level, &mut open, &mut lines);
        }
        if name == Some("Until") {
            open.pop();
        }
        if let Some(opener) = opener {
            let args = opener
                .pattern
                .captures(text)
                .map(|m| {
                    m.iter()
                        .skip(1)
                        .map(|g| line_piece(st, ctx, PieceOf::Text(g.map_or("", |g| g.as_str()))))
                        .collect()
                })
                .unwrap_or_default();
            lines.push(AlgLine {
                command: opener.command.to_owned(),
                args,
                comment,
                level,
                ..AlgLine::default()
            });
            if let Some(block) = opener.block
                && !matches!(opener.command, "Else" | "ElsIf")
            {
                open.push((block, level));
            }
            continue;
        }
        let ret = RETURN.captures(text);
        let said = ret
            .as_ref()
            .map_or(text, |r| r.get(1).map_or("", |g| g.as_str()));
        lines.push(AlgLine {
            command: "State".to_owned(),
            returns: ret.is_some(),
            text: Some(line_piece(st, ctx, PieceOf::Text(said))),
            comment,
            level,
            ..AlgLine::default()
        });
    }
    close(0, &mut open, &mut lines);
    if plain {
        ctx.note(
            st,
            body.text(),
            "This pseudocode has text outside its list, which the LaTeX has as lines of the algorithm.",
        );
    }
    Some(Kind::Algorithm {
        lines,
        caption,
        placement: placement.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // convert-b-11
    #[test]
    fn every_line_is_read_at_its_depth() {
        let read = |text: &str| {
            let mut out = Vec::new();
            lines_of(&parse_typst(text).children, 0, false, &mut out);
            out.into_iter()
                .map(|l| (l.depth, l.text, l.item))
                .collect::<Vec<_>>()
        };
        let line = |depth, text: &str, item| (depth, text.to_owned(), item);
        assert_eq!(
            read("*Input:* a \\\nPlain.\n\n+ *if* a\n  *then*\n  + b\n    - c\n+ d\n#enum[e][f]"),
            [
                line(0, "*Input:* a", false),
                line(0, "Plain.", false),
                line(0, "*if* a *then*", true),
                line(1, "b", true),
                line(2, "c", true),
                line(0, "d", true),
                line(0, "e", true),
                line(0, "f", true),
            ]
        );
        assert_eq!(read("1. a\n2. b").len(), 2);
    }
}
