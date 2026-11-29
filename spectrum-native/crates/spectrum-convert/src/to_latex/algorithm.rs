//! The house pseudocode (Input and Output lines, then a numbered list indented with `#h`) as
//! algpseudocode statements, each block's end put back where the indentation steps out of it.

use std::sync::LazyLock;

use regex::Regex;

use super::constructs::body_of;
use super::emit::{PieceOf, line_end, piece};
use super::jsre::re;
use super::state::{AlgLine, Ctx, Kind, State};
use crate::js::{round, trim};
use crate::typst_read::{Node, SyntaxKind, call_of, markup_of};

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
static ITEM: LazyLock<Regex> =
    LazyLock::new(|| re(r"^[+-]\s+((?:#h\(\s*\d*\.?\d+em\s*\)\s*)*)([\s\S]*)$"));
static INDENT: LazyLock<Regex> = LazyLock::new(|| re(r"#h\(\s*(\d*\.?\d+)em\s*\)"));
static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| re(r"\s*#h\(1fr\)\s*\$triangle\.r\$\s*([\s\S]*)$"));
static END: LazyLock<Regex> = LazyLock::new(|| re(r"^\*end(?:\s+\w+)?\*\s*$"));
static RETURN: LazyLock<Regex> = LazyLock::new(|| re(r"^\*return\*\s*([\s\S]*)$"));

/// The pseudocode's lines: each item of the list a line, and the lines before it as they break.
fn texts_of(markup: Option<&Node>) -> Vec<String> {
    let mut texts = Vec::new();
    let mut line = String::new();
    let flush = |line: &mut String, texts: &mut Vec<String>| {
        if !trim(line).is_empty() {
            texts.push(trim(line).to_owned());
        }
        line.clear();
    };
    for n in markup.map_or(&[][..], |m| &m.children) {
        if matches!(n.kind, SyntaxKind::EnumItem | SyntaxKind::ListItem) {
            flush(&mut line, &mut texts);
            texts.push(trim(&LINE_FOLD.replace_all(n.text(), " ")).to_owned());
        } else if line_end(n) {
            flush(&mut line, &mut texts);
        } else {
            line.push_str(n.text());
        }
    }
    flush(&mut line, &mut texts);
    texts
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

/// The house pseudocode as algpseudocode statements.
pub(crate) fn algorithm_record(
    body: &Node,
    caption: Option<usize>,
    placement: String,
    st: &mut State,
    ctx: &mut Ctx,
) -> Kind {
    ctx.used.add("algorithm");
    let align = call_of(Some(body)).filter(|c| c.name.as_deref() == Some("align"));
    let markup =
        markup_of(Some(body)).or_else(|| markup_of(align.as_ref().and_then(|a| body_of(a, 1))));
    let mut lines: Vec<AlgLine> = Vec::new();
    let mut open: Vec<(&'static str, usize)> = Vec::new();
    for raw in texts_of(markup) {
        if let Some(io) = IN_OUT.captures(&raw) {
            lines.push(AlgLine {
                command: if &io[1] == "Input" {
                    "Require"
                } else {
                    "Ensure"
                }
                .to_owned(),
                text: Some(piece(st, ctx, PieceOf::Text(&io[2]))),
                ..AlgLine::default()
            });
            continue;
        }
        let Some(item) = ITEM.captures(&raw) else {
            continue;
        };
        let level = level_of(&item[1]);
        let mut text = &item[2];
        // a comment at the end of the line
        let mut comment = None;
        if let Some(c) = COMMENT.captures(text) {
            comment = Some(piece(st, ctx, PieceOf::Text(&c[1])));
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
                        .map(|g| piece(st, ctx, PieceOf::Text(g.map_or("", |g| g.as_str()))))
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
            text: Some(piece(st, ctx, PieceOf::Text(said))),
            comment,
            level,
            ..AlgLine::default()
        });
    }
    close(0, &mut open, &mut lines);
    Kind::Algorithm {
        lines,
        caption,
        placement,
    }
}
