//! Embedded expressions, `#…` in markup: statements, house constructs, the document's own values
//! and functions, a package's drawings, and code pandoc reads itself.

use std::sync::LazyLock;

use regex::Regex;

use super::constructs::construct;
use super::emit::{
    alone, appendix_numbering, comment, comment_text, emit, emit_text, is_quiet, label_after,
    own_line,
};
use super::facts::{
    Definition, is_statement, note_rule, package_of, read_statement, set_rule, sink_name,
};
use super::figures::figure_record;
use super::inline::inline_call;
use super::jsre::re;
use super::state::{Block, Ctx, Kind, State, rooted};
use crate::floats::TableEnv;
use crate::typst_read::{
    Call, Node, SyntaxKind, call_of, find_all, markup_of, markup_text, significant, string_of,
};

/// How deep the document's own values may hold one another. 2.8 followed them without end, so two
/// that hold each other stopped the conversion.
pub(super) const VALUE_DEPTH: usize = 32;

/// An embedded expression, `#…` with its hash at `nodes[i]`, as pandoc's input, and the index
/// past it. top: in a file's own markup, where the comments on lines of their own inside an
/// expression over several lines (a figure, the title block) come over just before it.
pub(crate) fn embedded(
    nodes: &mut Vec<Node>,
    i: usize,
    st: &mut State,
    ctx: &mut Ctx,
    top: bool,
) -> (String, usize) {
    let Some(node) = nodes.get(i + 1) else {
        return (String::new(), i + 1);
    };
    if is_statement(node.kind) {
        let semicolon = nodes
            .get(i + 2)
            .is_some_and(|n| n.is(SyntaxKind::Semicolon));
        return (statement(node, st, ctx), i + 2 + usize::from(semicolon));
    }
    let starts = nodes[..i].iter().all(|n| is_quiet(n.kind));
    let mut before = String::new();
    if top && st.body && !node.is(SyntaxKind::ContentBlock) {
        let hoisted = find_all(node, &mut |n, _| {
            n.is(SyntaxKind::LineComment) && own_line(n)
        });
        for text in hoisted.into_iter().map(comment_text) {
            if text.is_empty() {
                continue;
            }
            before.push_str(&comment(text, starts, st));
            if !starts {
                before.push('\n');
            }
        }
    }
    let (text, next) = expression(nodes, i, st, ctx, top);
    (before + &text, next)
}

static BREAKABLE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^show\s+figure\s*:\s*set\s+block\(\s*breakable\s*:\s*true\s*\)$"));

/// An embedded expression as [`embedded`] has it, without the comments it holds.
fn expression(
    nodes: &mut Vec<Node>,
    i: usize,
    st: &mut State,
    ctx: &mut Ctx,
    top: bool,
) -> (String, usize) {
    let node = nodes[i + 1].clone();
    let semicolon = nodes
        .get(i + 2)
        .is_some_and(|n| n.is(SyntaxKind::Semicolon));
    let next = i + 2 + usize::from(semicolon);
    let picture = |what: String, st: &mut State, ctx: &mut Ctx| {
        picture_of(&node, !alone(nodes, i, next), what, st, ctx)
    };
    match node.kind {
        SyntaxKind::ModuleInclude => {
            let target = string_of(node.children.iter().find(|c| c.is(SyntaxKind::Str)));
            let path = target.and_then(|t| ctx.include(st, &t));
            return (st.block(Kind::Include { path }), next);
        }
        SyntaxKind::FuncCall => return embedded_call(nodes, i, st, ctx),
        SyntaxKind::ContentBlock => {
            let inner: &[Node] = markup_of(Some(&node)).map_or(&[], |m| &m.children);
            // a table that may run across pages, as the house writes xltabular:
            // #[ #show figure: set block(breakable: true) #figure(table(…)) ]
            let breakable = inner
                .iter()
                .any(|n| n.is(SyntaxKind::ShowRule) && BREAKABLE.is_match(n.text()));
            let at = (1..inner.len()).find(|&k| {
                inner[k - 1].is(SyntaxKind::Hash)
                    && call_of(Some(&inner[k])).is_some_and(|figure| {
                        figure.name.as_deref() == Some("figure")
                            && call_of(figure.positional(0))
                                .is_some_and(|t| t.name.as_deref() == Some("table"))
                    })
            });
            if let (true, Some(at)) = (breakable, at)
                && let Some(figure) = call_of(Some(&inner[at]))
                && let Some(mut kind) = figure_record(&figure, st, ctx)
            {
                if let Kind::Table(table) = &mut kind {
                    table.model.env = TableEnv::Xltabular;
                }
                let block = Block {
                    kind,
                    label: label_after(inner, at + 1).0,
                    line: st.line_at(&inner[at]),
                };
                return (st.block(block), next);
            }
            return (emit(inner, st, ctx, top), next);
        }
        SyntaxKind::Ident => {
            let name = node.text();
            match ctx.facts.functions.get(name).cloned() {
                // a function named but not called prints nothing worth having
                Some(def) if def.params.is_some() => return (String::new(), next),
                Some(def) if !def.simple => {
                    let what = format!("the value {name} the document works out");
                    return (picture(what, st, ctx), next);
                }
                Some(def) => return (value_markup(&def, st, ctx), next),
                None => {
                    if let Some(from) = package_of(Some(name), &ctx.facts) {
                        let what = format!("what {from} gives for {name}");
                        return (picture(what, st, ctx), next);
                    }
                }
            }
        }
        SyntaxKind::CodeBlock
        | SyntaxKind::Contextual
        | SyntaxKind::Conditional
        | SyntaxKind::ForLoop
        | SyntaxKind::WhileLoop => {
            return (
                picture("the output of Typst scripting".to_owned(), st, ctx),
                next,
            );
        }
        _ => {}
    }
    let code = code(&node, st, ctx, None, 0);
    (format!("#{code}{}", if semicolon { ";" } else { "" }), next)
}

/// A value of the document's own as the markup it stands for.
fn value_markup(def: &Definition, st: &mut State, ctx: &mut Ctx) -> String {
    if st.values >= VALUE_DEPTH {
        return String::new();
    }
    st.values += 1;
    let out = match def.body.kind {
        SyntaxKind::ContentBlock => {
            let inner: &[Node] = markup_of(Some(&def.body)).map_or(&[], |m| &m.children);
            emit(inner, st, ctx, false)
        }
        SyntaxKind::Str => emit_text(&markup_text(Some(&def.body)).unwrap_or_default(), st, ctx),
        _ => format!("#{}", code(&def.body, st, ctx, None, 0)),
    };
    st.values -= 1;
    out
}

fn is_appendix(rule: &Node) -> bool {
    set_rule(rule).is_some_and(|r| {
        r.name.as_deref() == Some("heading") && appendix_numbering(r.named("numbering"))
    })
}

/// A statement in markup: the preamble's are read as facts; in the body a page numbering or the
/// appendix's is a block.
fn statement(node: &Node, st: &mut State, ctx: &mut Ctx) -> String {
    // a rule of a file the document imports is not the document's
    if ctx.importing && matches!(node.kind, SyntaxKind::SetRule | SyntaxKind::ShowRule) {
        return String::new();
    }
    if st.body && !(node.is(SyntaxKind::SetRule) && is_appendix(node)) {
        if matches!(node.kind, SyntaxKind::SetRule | SyntaxKind::ShowRule) {
            note_rule(node, true, st, ctx);
        }
    }
    if st.body && node.is(SyntaxKind::SetRule) {
        let Some(rule) = set_rule(node) else {
            return String::new();
        };
        let numbering = rule.named("numbering");
        return match (rule.name.as_deref(), numbering) {
            (Some("page"), Some(numbering)) => st.block(Kind::Numbering {
                style: string_of(Some(numbering)),
            }),
            (Some("heading"), _) if appendix_numbering(numbering) => st.block(Kind::Appendix),
            _ => String::new(),
        };
    }
    if !(st.body && node.is(SyntaxKind::ShowRule)) {
        read_statement(node, st, ctx);
    }
    String::new()
}

/// A call embedded in markup: a house construct, an inline command, the document's own function
/// or a package's.
fn embedded_call(
    nodes: &mut Vec<Node>,
    i: usize,
    st: &mut State,
    ctx: &mut Ctx,
) -> (String, usize) {
    let node = nodes[i + 1].clone();
    let semicolon = nodes
        .get(i + 2)
        .is_some_and(|n| n.is(SyntaxKind::Semicolon));
    let next = i + 2 + usize::from(semicolon);
    let Some(call) = call_of(Some(&node)) else {
        return (String::new(), next);
    };
    if let Some(kind) = construct(&call, st, ctx) {
        let (label, end) = label_after(nodes, i + 2);
        let stays = matches!(kind, Kind::Equation { .. });
        let next = if label.is_some() { end } else { next };
        let held = Block {
            kind,
            label,
            line: st.line_at(&node),
        };
        let text = if stays {
            st.inline_block(held)
        } else {
            st.block(held)
        };
        return (text, next);
    }
    if let Some((text, inline_next)) = inline_call(&call, nodes, i + 2, st, ctx) {
        return (text, inline_next.unwrap_or(next));
    }
    let name = call.name.as_deref().filter(|n| !n.is_empty());
    let def = name.and_then(|n| ctx.facts.functions.get(n).cloned());
    if let (Some(name), Some(def)) = (name, def.filter(|d| d.params.is_some())) {
        if def.simple
            && st.depth < 8
            && let Some(expanded) = user_call(&def, &call, st, ctx)
        {
            return (expanded, next);
        }
        // a function with logic: the text given to it, or a picture of what it makes from none
        let contents: Vec<&Node> = call
            .args
            .iter()
            .filter_map(|a| a.value.filter(|v| v.is(SyntaxKind::ContentBlock)))
            .chain(call.bodies.iter().copied())
            .collect();
        if contents.is_empty() {
            let what = format!("the output of the document’s own function {name}");
            return (
                picture_of(&node, !alone(nodes, i, next), what, st, ctx),
                next,
            );
        }
        ctx.note(
            st,
            node.text(),
            format!(
                "The document’s own function {name} does more than Spectrum can write in LaTeX, so only the text given to it was kept."
            ),
        );
        let texts: Vec<String> = contents
            .into_iter()
            .map(|c| {
                let inner: &[Node] = markup_of(Some(c)).map_or(&[], |m| &m.children);
                emit(inner, st, ctx, false)
            })
            .collect();
        return (texts.join(" "), next);
    }
    if let Some(from) = package_of(name, &ctx.facts) {
        let what = format!("a drawing made with {from}");
        return (
            picture_of(&node, !alone(nodes, i, next), what, st, ctx),
            next,
        );
    }
    let code = code(&node, st, ctx, None, 0);
    (format!("#{code}{}", if semicolon { ";" } else { "" }), next)
}

/// What LaTeX can't have, as a picture Typst compiles: in its line, or a block of its own.
pub(super) fn picture(node: &Node, inline: bool, what: String, st: &State, ctx: &mut Ctx) -> Kind {
    ctx.pictures.push(super::state::Picture {
        body: Some(rooted(node, &st.file)),
        file: st.file.clone(),
        what: Some(what),
        ..Default::default()
    });
    Kind::Picture {
        picture: ctx.pictures.len() - 1,
        inline,
    }
}

/// A table or a grid (`what`) whose cells only Typst can work out, as a picture.
pub(super) fn drawn(what: &str, node: &Node, st: &State, ctx: &mut Ctx) -> Kind {
    drawn_note(what, node, st, ctx);
    picture(
        node,
        false,
        format!("a {what} the document works out"),
        st,
        ctx,
    )
}

pub(super) fn drawn_note(what: &str, node: &Node, st: &State, ctx: &mut Ctx) {
    ctx.note(
        st,
        node.text(),
        format!("Spectrum can’t read this {what} without running Typst, so the LaTeX has it as a picture."),
    );
}

/// A [`picture`] held in its place.
fn picture_of(node: &Node, inline: bool, what: String, st: &mut State, ctx: &mut Ctx) -> String {
    let record = picture(node, inline, what, st, ctx);
    if inline {
        st.inline_block(record)
    } else {
        st.block(record)
    }
}

/// Whether a child at index of parent stands for itself: not a named argument's name or a field's.
fn own_name(parent: Option<&Node>, index: usize) -> bool {
    !parent.is_some_and(|p| {
        (p.is(SyntaxKind::Named) && index == 0) || (p.is(SyntaxKind::FieldAccess) && index > 0)
    })
}

/// Code as pandoc's input: its content blocks read as markup, the document's own values and
/// functions put in and a package's calls as pictures, so pandoc never meets a name it doesn't
/// know.
pub(crate) fn code(
    node: &Node,
    st: &mut State,
    ctx: &mut Ctx,
    parent: Option<&Node>,
    index: usize,
) -> String {
    match node.kind {
        SyntaxKind::ContentBlock => {
            let inner: &[Node] = markup_of(Some(node)).map_or(&[], |m| &m.children);
            return format!("[{}]", emit(inner, st, ctx, false));
        }
        SyntaxKind::LineComment | SyntaxKind::BlockComment => return String::new(),
        SyntaxKind::Ident if own_name(parent, index) && st.values < VALUE_DEPTH => {
            let def = ctx.facts.functions.get(node.text());
            if let Some(def) = def.filter(|d| d.params.is_none() && d.simple).cloned() {
                st.values += 1;
                let out = format!("({})", code(&def.body, st, ctx, None, 0));
                st.values -= 1;
                return out;
            }
        }
        SyntaxKind::FuncCall => {
            if let Some(call) = call_of(Some(node)) {
                let name = call.name.as_deref().filter(|n| !n.is_empty());
                let def = name.and_then(|n| ctx.facts.functions.get(n).cloned());
                if let Some(def) = &def
                    && def.params.is_some()
                    && def.simple
                    && st.depth < 8
                    && let Some(expanded) = user_call(def, &call, st, ctx)
                {
                    return format!("[{expanded}]");
                }
                let what = match package_of(name, &ctx.facts) {
                    Some(from) => Some(format!("a drawing made with {from}")),
                    None => def.map(|_| {
                        format!(
                            "the output of the document’s own function {}",
                            name.unwrap_or_default()
                        )
                    }),
                };
                if let Some(what) = what {
                    return format!("[{}]", picture_of(node, true, what, st, ctx));
                }
            }
        }
        _ => {}
    }
    if node.children.is_empty() {
        return node.text().to_owned();
    }
    node.children
        .iter()
        .enumerate()
        .map(|(k, c)| code(c, st, ctx, Some(node), k))
        .collect()
}

/// What may stand in for a parameter without brackets around it.
fn is_atomic(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::ContentBlock
            | SyntaxKind::Str
            | SyntaxKind::Ident
            | SyntaxKind::FieldAccess
            | SyntaxKind::FuncCall
            | SyntaxKind::Numeric
            | SyntaxKind::Int
            | SyntaxKind::Float
            | SyntaxKind::Bool
            | SyntaxKind::None
            | SyntaxKind::Auto
            | SyntaxKind::Parenthesized
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Label
            | SyntaxKind::CodeBlock
            | SyntaxKind::Raw
    )
}

/// What a call's arguments are bound to, for filling a function's body in.
struct Bound<'a> {
    values: Vec<(&'a str, &'a Node)>,
    sink: Option<&'a str>,
    /// What the sink passes on, as it was written.
    sunk: String,
}

impl Bound<'_> {
    /// The body with each parameter's use, not a named argument's name or a field's, taking the
    /// argument's code.
    fn fill(&self, node: &Node, parent: Option<&Node>, index: usize) -> String {
        if self.sink.is_some() && node.is(SyntaxKind::Spread) && sink_name(node) == self.sink {
            return self.sunk.clone();
        }
        if node.is(SyntaxKind::Ident)
            && own_name(parent, index)
            && let Some((_, value)) = self.values.iter().find(|(name, _)| *name == node.text())
        {
            return if is_atomic(value.kind) {
                value.text().to_owned()
            } else {
                format!("({})", value.text())
            };
        }
        if node.children.is_empty() {
            return node.text().to_owned();
        }
        node.children
            .iter()
            .enumerate()
            .map(|(k, c)| self.fill(c, Some(node), k))
            .collect()
    }
}

/// A call of the document's own simple function as the markup it stands for, read again; None
/// when its arguments don't fit.
fn user_call(def: &Definition, call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<String> {
    let params = def.params.as_ref().map(significant).unwrap_or_default();
    let mut positional = call
        .args
        .iter()
        .filter(|a| a.name.is_none())
        .filter_map(|a| a.value)
        .chain(call.bodies.iter().copied());
    // a name given twice keeps its first place and its last value, as a Map does
    let mut named: Vec<(&str, Option<&Node>)> = Vec::new();
    for a in &call.args {
        let Some(name) = a.name.as_deref() else {
            continue;
        };
        match named.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = a.value,
            None => named.push((name, a.value)),
        }
    }
    let mut values: Vec<(&str, Option<&Node>)> = Vec::new();
    let mut bind = |name, value| match values.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = value,
        None => values.push((name, value)),
    };
    let mut sink = None;
    for p in params {
        match p.kind {
            SyntaxKind::Ident => bind(p.text(), positional.next()),
            SyntaxKind::Spread => sink = sink_name(p),
            SyntaxKind::Named => {
                let name = p.children.first().map_or("", Node::text);
                let given = named.iter().position(|(n, _)| *n == name);
                let value = given
                    .and_then(|at| named.remove(at).1)
                    .or_else(|| significant(p).get(2).copied());
                bind(name, value);
            }
            _ => {}
        }
    }
    let left: Vec<&Node> = positional.collect();
    if !left.is_empty() && sink.is_none() {
        return None;
    }
    let values: Vec<(&str, &Node)> = values
        .into_iter()
        .map(|(name, value)| value.map(|v| (name, v)))
        .collect::<Option<_>>()?;
    // a sink passes on what no parameter took, positional and named, as it was written
    let passed: Vec<String> = left
        .iter()
        .map(|v| v.text().to_owned())
        .chain(
            named
                .iter()
                .map(|(name, v)| format!("{name}: {}", v.map_or("", Node::text))),
        )
        .collect();
    let bound = Bound {
        values,
        sink,
        sunk: passed.join(", "),
    };
    let text = bound.fill(&def.body, None, 0);
    let markup = if def.body.is(SyntaxKind::ContentBlock) {
        let mut inside = text.chars();
        inside.next();
        inside.next_back();
        inside.as_str().to_owned()
    } else if is_atomic(def.body.kind) {
        format!("#{text}")
    } else {
        format!("#({text})")
    };
    st.depth += 1;
    let out = emit_text(&markup, st, ctx);
    st.depth -= 1;
    Some(out)
}
