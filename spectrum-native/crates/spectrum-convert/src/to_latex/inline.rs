//! The calls that stay in their line (`#cite`, `#ref`, `#h`, `#v`, a full-width `#line`, today's
//! date, a word moved, scaled or hidden, a term list written as a call and the house `\Call`), and
//! equations.

use std::sync::LazyLock;

use regex::Regex;

use super::emit::{apart, citation, emit, emit_text};
use super::facts::{listed, tex_length};
use super::jsre::re;
use super::state::{Ctx, State};
use super::units::maths_units;
use crate::js::{fixed, trim};
use crate::typst_read::{
    Call, Node, SyntaxKind, call_of, label_name, leaf, markup_of, markup_text, significant,
    string_of,
};

static TODAY: LazyLock<Regex> = LazyLock::new(|| re(r"^datetime\.today\(\)"));
static FACTOR: LazyLock<Regex> = LazyLock::new(|| re(r"^(-?\d*\.?\d+)%$"));
static LINE_FOLD: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\n\s*"));

/// A call that stays in its line as pandoc's input, and the index past it when it takes more than
/// the call; None for any other call.
pub(crate) fn inline_call(
    call: &Call<'_>,
    nodes: &mut Vec<Node>,
    next: usize,
    st: &mut State,
    ctx: &mut Ctx,
) -> Option<(String, Option<usize>)> {
    if TODAY.is_match(call.node.text()) {
        return Some((st.inline("\\today"), None));
    }
    let text = |text: String| Some((text, None));
    match call.name.as_deref()? {
        name @ ("cite" | "ref") => text(reference(name, call, st, ctx)?),
        name @ ("h" | "v") => {
            let length = call.positional(0).map_or("", Node::text);
            let (fill, space) = if name == "h" {
                ("\\hfill", "\\hspace{")
            } else {
                ("\\vfill", "\\vspace{")
            };
            if length == "1fr" {
                return text(st.inline(fill));
            }
            text(match tex_length(length) {
                Some(tex) => st.inline(format!("{space}{tex}}}")),
                None => String::new(),
            })
        }
        "line" => (call.named("length").map(Node::text) == Some("100%"))
            .then(|| (st.inline("\\rule{\\linewidth}{0.4pt}"), None)),
        name @ ("move" | "scale" | "hide") => text(shifted(name, call, st, ctx)?),
        name @ ("skew" | "overline" | "repeat") => {
            // dropped by pandoc too, and with no counterpart in LaTeX's own text: their text,
            // with a note
            let body = markup_of(call.bodies.first().copied().or(call.positional(0)))?;
            ctx.note(
                st,
                call.node.text(),
                format!("LaTeX has no counterpart of #{name}, so only its text was kept."),
            );
            text(emit(&body.children, st, ctx, false))
        }
        name @ ("terms" | "terms.item") => text(terms(name, call, st, ctx)?),
        "smallcaps" => house_call(call, nodes, next, st, ctx),
        _ => None,
    }
}

/// `#cite` and `#ref` as their LaTeX commands; None when the call names no key.
fn reference(name: &str, call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<String> {
    let target = call.positional(0);
    let key = label_name(target)
        .or_else(|| {
            let inner = call_of(target)?;
            (inner.name.as_deref() == Some("label"))
                .then(|| string_of(inner.positional(0)))
                .flatten()
        })
        .filter(|k| !k.is_empty())?;
    let form = call.named("form");
    let form_name = string_of(form);
    if name == "ref" {
        let command = if form_name.as_deref() == Some("page") {
            "\\pageref{"
        } else {
            "\\cref{"
        };
        return Some(st.inline(format!("{command}{key}}}")));
    }
    if !ctx.bib_keys.contains(&key) {
        ctx.note(
            st,
            call.node.text(),
            format!("A citation of {key}, which no .bib file has, was left out."),
        );
        return Some(String::new());
    }
    ctx.cites_out.push(key.clone());
    let command = if form.is_some_and(|f| f.is(SyntaxKind::None)) {
        "nocite"
    } else {
        match form_name.as_deref() {
            Some("prose") => "textcite",
            Some("author") => "citeauthor",
            Some("year") => "citeyear",
            Some("full") => "fullcite",
            _ => "parencite",
        }
    };
    let supplement = call
        .named("supplement")
        .filter(|s| !matches!(s.kind, SyntaxKind::None | SyntaxKind::Auto));
    if let Some(s) = supplement.filter(|s| markup_text(Some(s)).is_none()) {
        ctx.note(
            st,
            call.node.text(),
            format!("Spectrum can’t read what is printed with the citation of {key}, so it was left out: {}", s.text()),
        );
    }
    Some(citation(
        &format!("\\{command}"),
        &[(supplement, &key)],
        st,
        ctx,
    ))
}

/// What pandoc drops with its text: a word raised or lowered, scaled, or hidden to leave its gap.
fn shifted(name: &str, call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<String> {
    let body = call
        .bodies
        .first()
        .copied()
        .or(call.positional(usize::from(name == "scale")));
    let body = markup_of(body)?;
    let content = emit(&body.children, st, ctx, false);
    let wrap = |open: String, st: &mut State| {
        let open = st.inline(format!("{open}{{"));
        let close = st.inline("}");
        format!("{open}{}{close}", apart(&content))
    };
    if name == "hide" {
        return Some(wrap("\\phantom".to_owned(), st));
    }
    if name == "move" {
        // Typst moves down for a positive dy, \raisebox up
        let dy = call.named("dy").map_or("", |n| trim(n.text()));
        let length = tex_length(dy.strip_prefix('-').unwrap_or(dy)).filter(|l| l != "\\fill");
        if call.named("dx").is_some() || (!dy.is_empty() && length.is_none()) {
            ctx.note(
                st,
                call.node.text(),
                "LaTeX has no counterpart of this #move, so its text stays where it is.",
            );
        }
        return Some(match length {
            Some(length) => {
                let sign = if dy.starts_with('-') { "" } else { "-" };
                wrap(format!("\\raisebox{{{sign}{length}}}"), st)
            }
            None => content,
        });
    }
    let factor = |node: Option<&Node>| {
        let text = trim(node.map_or("", Node::text));
        FACTOR.captures(text).map(|m| m[1].to_owned())
    };
    let (first, x, y) = (call.positional(0), call.named("x"), call.named("y"));
    let both = factor(first);
    if (first.is_some() && both.is_none())
        || (x.is_some() && factor(x).is_none())
        || (y.is_some() && factor(y).is_none())
    {
        ctx.note(
            st,
            call.node.text(),
            "LaTeX has no counterpart of this #scale, so its text is at its own size.",
        );
        return Some(content);
    }
    let share = |f: Option<String>| {
        let per_cent = f.or_else(|| both.clone()).unwrap_or_else(|| "100".into());
        fixed(per_cent.parse::<f64>().unwrap_or(f64::NAN) / 100.0, 3)
    };
    let (x, y) = (share(factor(x)), share(factor(y)));
    ctx.used.add("graphicx");
    let down = if y == x {
        String::new()
    } else {
        format!("[{y}]")
    };
    Some(wrap(format!("\\scalebox{{{x}}}{down}"), st))
}

/// A term list written as a call, which pandoc drops: `/ Term: description`, as the markup writes
/// one.
fn terms(name: &str, call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<String> {
    fn parts<'a>(c: &Call<'a>) -> Vec<&'a Node> {
        c.args
            .iter()
            .filter(|a| a.name.is_none())
            .filter_map(|a| a.value)
            .chain(c.bodies.iter().copied())
            .collect()
    }
    let items: Vec<Option<Vec<&Node>>> = if name == "terms.item" {
        vec![Some(parts(call))]
    } else {
        parts(call)
            .into_iter()
            .map(|v| match call_of(Some(v)) {
                Some(item) if item.name.as_deref() == Some("terms.item") => Some(parts(&item)),
                _ if v.is(SyntaxKind::Array) => Some(listed(v)),
                _ => None,
            })
            .collect()
    };
    if items.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for item in items {
        let item = item.filter(|i| i.len() == 2)?;
        let texts: Vec<String> = item
            .into_iter()
            .map(|n| {
                markup_text(Some(n)).map(|t| LINE_FOLD.replace_all(trim(&t), " ").into_owned())
            })
            .collect::<Option<_>>()?;
        lines.push(format!("/ {}", texts.join(": ")));
    }
    Some(emit_text(&lines.join("\n"), st, ctx))
}

/// A `#smallcaps[Name]` with no arguments: its name.
fn caps_name<'a>(call: &Call<'a>) -> Option<&'a str> {
    if !call.args.is_empty() {
        return None;
    }
    markup_of(call.bodies.first().copied()).map(Node::text)
}

/// The brackets of maths, `(…)`, when node is them.
fn bracketed(node: Option<&Node>) -> Option<&[Node]> {
    let node = node.filter(|n| n.is(SyntaxKind::MathDelimited))?;
    let kids = &node.children;
    (kids.first()?.text() == "(").then(|| &kids[1..kids.len().max(2) - 1])
}

/// The house `\Call`: `#smallcaps[F]$(args)$`, its arguments in maths, or `#smallcaps[F];(args)`,
/// its name and brackets as tokens and its arguments as they are.
fn house_call(
    call: &Call<'_>,
    nodes: &mut Vec<Node>,
    next: usize,
    st: &mut State,
    ctx: &mut Ctx,
) -> Option<(String, Option<usize>)> {
    let name = caps_name(call)?;
    let open_call = format!("\\Call{{{name}}}{{");
    let only = nodes
        .get(next)
        .filter(|n| n.is(SyntaxKind::Equation))
        .and_then(|n| n.children.iter().find(|c| c.is(SyntaxKind::Math)))
        .map(significant)
        .unwrap_or_default();
    if let [one] = only.as_slice()
        && let Some(inner) = bracketed(Some(one))
    {
        let args: String = inner.iter().map(Node::text).collect();
        let open = st.inline(open_call);
        let close = st.inline("}");
        return Some((format!("{open}${args}${close}"), Some(next + 1)));
    }
    if !nodes.get(next).is_some_and(|n| n.is(SyntaxKind::Semicolon)) {
        return None;
    }
    let mut at = next + 1;
    if nodes
        .get(at)
        .is_some_and(|n| n.is(SyntaxKind::Space) && !n.text().contains('\n'))
    {
        at += 1;
    }
    let open = nodes
        .get(at)
        .filter(|n| n.is(SyntaxKind::Text) && n.text().starts_with('('))?;
    let (source, start) = (std::sync::Arc::clone(open.source()), open.start);
    let mut depth = 0i64;
    for j in at..nodes.len() {
        if !nodes[j].is(SyntaxKind::Text) {
            continue;
        }
        let end = nodes[j].end;
        for k in nodes[j].start..end {
            match source.as_bytes()[k] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        let inner = &source[start + 1..k];
                        // the text after the bracket stays for the markup that follows
                        let rest =
                            (k + 1 < end).then(|| leaf(SyntaxKind::Text, &source, k + 1, end));
                        nodes.splice(at..=j, rest);
                        let open = st.inline(open_call);
                        let args = emit_text(inner, st, ctx);
                        let close = st.inline("}");
                        return Some((format!("{open}{}{close}", apart(&args)), Some(at)));
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// An equation's nodes as pandoc's input, the house `\Call`'s name and brackets as string tokens.
fn write_maths(node: &Node, st: &mut State) -> String {
    if node.children.is_empty() {
        return node.text().to_owned();
    }
    let kids = &node.children;
    let mut text = String::new();
    let mut k = 0;
    while k < kids.len() {
        let call = if kids[k].is(SyntaxKind::Hash) {
            call_of(kids.get(k + 1))
        } else {
            None
        };
        let name = call
            .filter(|c| c.name.as_deref() == Some("smallcaps"))
            .and_then(|c| caps_name(&c));
        let semicolon = kids.get(k + 2).is_some_and(|n| n.is(SyntaxKind::Semicolon));
        let mut at = k + 2 + usize::from(semicolon);
        if semicolon && kids.get(at).is_some_and(|n| n.is(SyntaxKind::Space)) {
            at += 1;
        }
        if let (Some(name), Some(inner)) = (name, bracketed(kids.get(at))) {
            let open = st.inline(format!("\\Call{{{name}}}{{"));
            let args: String = inner.iter().map(|c| write_maths(c, st)).collect();
            let close = st.inline("}");
            text.extend(["\"", &open, "\"", &args, "\"", &close, "\""]);
            k = at + 1;
            continue;
        }
        text.push_str(&write_maths(&kids[k], st));
        k += 1;
    }
    text
}

/// An equation as pandoc's input: the house `\Call`'s name and brackets as string tokens, each
/// typed quantity one token.
pub(crate) fn maths(node: &Node, st: &mut State, ctx: &mut Ctx) -> String {
    let written = write_maths(node, st);
    maths_units(&written, st, ctx)
}
