//! The calls that are house constructs, each as its record: headings, equations, the title block
//! and title pages, outlines, the bibliography, theorems and proofs. Figures, grids and tables
//! have files of their own.

use std::sync::LazyLock;

use regex::Regex;

use super::embedded::drawn;
use super::emit::{PieceOf, is_aligned, line_end, piece};
use super::figures::{figure_record, grid_record, listing};
use super::jsre::re;
use super::state::{Align, Ctx, Kind, State, TitleItem};
use super::tables::table_record;
use crate::typst_read::{Call, Node, SyntaxKind, call_of, find_all, markup_of, significant};

/// Nodes split into runs where at(node) holds, without those nodes.
pub(crate) fn split_at(nodes: &[Node], at: impl Fn(&Node) -> bool) -> Vec<&[Node]> {
    let mut out = Vec::new();
    let mut from = 0;
    for (k, n) in nodes.iter().enumerate() {
        if at(n) {
            out.push(&nodes[from..k]);
            from = k + 1;
        }
    }
    out.push(&nodes[from..]);
    out
}

/// Whether a line holds more than space and comments.
pub(crate) fn filled(line: &[Node]) -> bool {
    line.iter().any(|n| {
        !matches!(
            n.kind,
            SyntaxKind::Space | SyntaxKind::LineComment | SyntaxKind::BlockComment
        )
    })
}

/// Whether a node prints the document's title with `#title()`.
fn titled_node(node: &Node) -> bool {
    !find_all(node, &mut |m, _| {
        call_of(Some(m)).is_some_and(|c| c.name.as_deref() == Some("title") && c.args.is_empty())
    })
    .is_empty()
}

/// Whether markup prints the document's title with `#title()`.
pub(crate) fn titled(nodes: &[Node]) -> bool {
    nodes.iter().any(titled_node)
}

/// A line that is one `#v(…)`: its length; None for any other.
fn space_of(line: &[Node]) -> Option<String> {
    let nodes: Vec<&Node> = line.iter().filter(|n| !n.is(SyntaxKind::Space)).collect();
    let [hash, call] = nodes.as_slice() else {
        return None;
    };
    let call = call_of(Some(call)).filter(|_| hash.is(SyntaxKind::Hash))?;
    (call.name.as_deref() == Some("v"))
        .then(|| call.positional(0).map_or("", Node::text).to_owned())
}

static BOLD: LazyLock<Regex> = LazyLock::new(|| re("bold"));
static ITALIC: LazyLock<Regex> = LazyLock::new(|| re("italic"));

/// A line of a title page: a `#v(…)`, else the title or a text piece, with the size and weight a
/// `#text` gives.
fn title_item(line: &[Node], st: &mut State, ctx: &mut Ctx) -> TitleItem {
    if let Some(space) = space_of(line) {
        return TitleItem::Space(space);
    }
    let nodes: Vec<&Node> = line.iter().filter(|n| !n.is(SyntaxKind::Space)).collect();
    let call = match nodes.as_slice() {
        [hash, call] if hash.is(SyntaxKind::Hash) => {
            call_of(Some(call)).filter(|c| c.name.as_deref() == Some("text"))
        }
        _ => None,
    };
    let title = titled(line);
    let named = |name: &str| call.as_ref().and_then(|c| c.named(name)).map(Node::text);
    let (size, weight, style) = (named("size"), named("weight"), named("style"));
    let text = if title {
        None
    } else {
        let of = match &call {
            Some(c) => c.bodies.first().copied().or(c.positional(0)).into(),
            None => PieceOf::Nodes(line),
        };
        Some(piece(st, ctx, of))
    };
    TitleItem::Line {
        title,
        size: size.map(str::to_owned),
        bold: BOLD.is_match(weight.unwrap_or("")),
        italic: ITALIC.is_match(style.unwrap_or("")),
        text,
    }
}

/// A title block's lines, at `\` or a line's end, each `#v(…)` that starts one a line of its own.
fn title_lines(markup: &Node) -> Vec<&[Node]> {
    let mut out = Vec::new();
    for line in split_at(&markup.children, line_end) {
        if !filled(line) {
            continue;
        }
        let mut k = line
            .iter()
            .position(|n| !n.is(SyntaxKind::Space))
            .unwrap_or(0);
        while line.get(k).is_some_and(|n| n.is(SyntaxKind::Hash))
            && call_of(line.get(k + 1)).is_some_and(|c| c.name.as_deref() == Some("v"))
            && filled(&line[k + 2..])
        {
            out.push(&line[k..k + 2]);
            k += 2;
            while line.get(k).is_some_and(|n| n.is(SyntaxKind::Space)) {
                k += 1;
            }
        }
        out.push(&line[k..]);
    }
    out
}

static ALIGN_WORDS: LazyLock<Regex> = LazyLock::new(|| re(r"[\s+]+"));

/// An alignment, `center + horizon` or `right`.
pub(crate) fn align_of(node: Option<&Node>) -> Align {
    let text = node.map_or("", Node::text);
    let words: Vec<&str> = ALIGN_WORDS.split(text).collect();
    let h = words
        .iter()
        .find(|w| matches!(**w, "left" | "start" | "center" | "right" | "end"))
        .map(|w| match *w {
            "start" => "left",
            "end" => "right",
            other => other,
        });
    let v = words
        .iter()
        .find(|w| matches!(**w, "top" | "horizon" | "bottom"))
        .map_or("top", |w| *w);
    Align {
        h: h.map(str::to_owned),
        v: v.to_owned(),
    }
}

static OUTLINE_IMAGE: LazyLock<Regex> = LazyLock::new(|| re(r"kind:\s*image"));
static OUTLINE_TABLE: LazyLock<Regex> = LazyLock::new(|| re(r"kind:\s*table"));
static COUNTER_UPDATE: LazyLock<Regex> = LazyLock::new(|| re(r"^counter\([\s\S]*\)\.update\("));

/// A call's body: the content block after it, else its n-th positional argument.
pub(crate) fn body_of<'a>(call: &Call<'a>, n: usize) -> Option<&'a Node> {
    call.bodies.first().copied().or(call.positional(n))
}

/// The title block or a title page, from an `#align` whose markup prints the title.
fn title_block(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<Kind> {
    let markup = markup_of(body_of(call, 1)).filter(|m| titled(&m.children))?;
    let lines = title_lines(markup);
    let align = align_of(call.positional(0));
    // a title page fills a page of its own: centred down it, or with space pushing its foot down
    if align.v != "top" || lines.iter().any(|l| space_of(l).as_deref() == Some("1fr")) {
        let items = lines.iter().map(|l| title_item(l, st, ctx)).collect();
        return Some(Kind::Titlepage { align, items });
    }
    // the title block: the title, then the author and date lines
    let lines = lines
        .into_iter()
        .filter(|l| !titled(l) && space_of(l).is_none())
        .map(|l| piece(st, ctx, PieceOf::Nodes(l)))
        .collect();
    Some(Kind::Maketitle { lines })
}

/// A picture set in the middle or on the right, which pandoc would write on the left.
fn aligned(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<Kind> {
    let env = match align_of(call.positional(0)).h.as_deref() {
        Some("center") => "center",
        Some("right") => "flushright",
        _ => return None,
    };
    let body = body_of(call, 1)?;
    let is_picture =
        |n: &Node| call_of(Some(n)).is_some_and(|c| c.name.as_deref() == Some("image"));
    if find_all(body, &mut |n, _| is_picture(n)).is_empty() {
        return None;
    }
    let body = piece(st, ctx, PieceOf::Node(body));
    Some(Kind::Aligned { env, body })
}

/// A page of its own: a title page, as the converter writes one,
/// `#page(numbering: none)[#align(center)[...]]` aligned any way, or any other page's text.
fn page(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<Kind> {
    let body = body_of(call, 0).filter(|b| markup_of(Some(b)).is_some())?;
    let inner = markup_of(Some(body)).map(significant).unwrap_or_default();
    let aligned = match inner.as_slice() {
        [hash, call] if hash.is(SyntaxKind::Hash) => {
            call_of(Some(call)).filter(|c| c.name.as_deref() == Some("align"))
        }
        _ => None,
    };
    let markup = aligned.as_ref().and_then(|a| markup_of(body_of(a, 1)));
    let blank = call
        .named("numbering")
        .is_some_and(|n| n.is(SyntaxKind::None));
    if let (Some(markup), true) = (markup, blank) {
        let align = align_of(aligned.as_ref().and_then(|a| a.positional(0)));
        let items = title_lines(markup)
            .into_iter()
            .map(|l| title_item(l, st, ctx))
            .collect();
        return Some(Kind::Titlepage { align, items });
    }
    // any other page of its own keeps its text, on a page of its own
    Some(Kind::Page {
        blank,
        body: piece(st, ctx, PieceOf::Node(body)),
    })
}

/// A theorem-like environment or a proof, with its optional title.
fn theorem(
    name: &str,
    title: Option<&Node>,
    call: &Call<'_>,
    st: &mut State,
    ctx: &mut Ctx,
) -> Kind {
    let title = title.map(|t| piece(st, ctx, PieceOf::Node(t)));
    Kind::Theorem {
        name: name.to_owned(),
        title,
        body: piece(st, ctx, body_of(call, 0).into()),
    }
}

/// A call that is a house construct, as its record; None for anything pandoc writes itself.
pub(crate) fn construct(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<Kind> {
    let Some(name) = call.name.as_deref() else {
        // the counts an appendix or new page numbering starts again, which LaTeX's own commands do
        return COUNTER_UPDATE
            .is_match(call.node.text())
            .then(|| Kind::Raw {
                latex: String::new(),
            });
    };
    match name {
        "figure" => figure_record(call, st, ctx),
        "raw" if call.named("block").map(Node::text) == Some("true") => {
            listing(call.node, None, ctx)
        }
        "grid" => Some(grid_record(call, st, ctx)),
        "table" => Some(
            table_record(call, None, st, ctx).unwrap_or_else(|| drawn("table", call.node, st, ctx)),
        ),
        "math.equation" => {
            let maths = call
                .args
                .iter()
                .filter(|a| a.name.is_none())
                .filter_map(|a| a.value)
                .find(|v| v.is(SyntaxKind::Equation))?;
            if call.named("block").map(Node::text) != Some("true") {
                return None;
            }
            let numbered = call
                .named("numbering")
                .map_or(ctx.facts.equation_numbers, |n| !n.is(SyntaxKind::None));
            // `_ => [(B)]`, the same words whatever the number
            let tag = call
                .named("numbering")
                .filter(|n| n.is(SyntaxKind::Closure))
                .and_then(|n| markup_of(n.children.last()))
                .filter(|words| find_all(words, &mut |n, _| n.is(SyntaxKind::Hash)).is_empty())
                .cloned();
            Some(Kind::Equation {
                numbered,
                tag: tag.map(|words| piece(st, ctx, PieceOf::Text(words.text()))),
                maths: piece(st, ctx, PieceOf::Node(maths)),
                aligned: is_aligned(maths.text()),
            })
        }
        "heading" => Some(Kind::Heading {
            level: call
                .named("level")
                .map_or(Some(1), |l| l.text().parse().ok()),
            numbered: !call
                .named("numbering")
                .is_some_and(|n| n.is(SyntaxKind::None)),
            title: piece(st, ctx, body_of(call, 0).into()),
        }),
        "align" => title_block(call, st, ctx).or_else(|| aligned(call, st, ctx)),
        "page" => page(call, st, ctx),
        "outline" => {
            let target = call.named("target").map_or("", Node::text);
            Some(Kind::Outline(if OUTLINE_IMAGE.is_match(target) {
                "listoffigures"
            } else if OUTLINE_TABLE.is_match(target) {
                "listoftables"
            } else {
                "tableofcontents"
            }))
        }
        "bibliography" => Some(Kind::Bibliography),
        "pagebreak" => Some(Kind::Raw {
            latex: "\\clearpage".to_owned(),
        }),
        "proof" | "solution" => Some(theorem(name, call.named("name"), call, st, ctx)),
        _ if ctx.facts.theorem(name).is_some() => {
            ctx.used.add(format!("theorem:{name}"));
            Some(theorem(name, call.named("title"), call, st, ctx))
        }
        _ => None,
    }
}
