//! The pre-pass: one Typst file's syntax tree made ready for pandoc. Every house construct is held
//! as a block or a token, the document's own functions are expanded, rules and comments are taken
//! out, and everything else stays as written.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;

use super::embedded::embedded;
use super::facts::{PAGE_NUMBER, edge_markup, is_statement, set_rule};
use super::figures::{listing, raw_parts};
use super::inline::maths;
use super::jsre::re;
use super::state::{Block, Ctx, Kind, Paragraph, State};
use super::units::units;
use crate::js::trim;
use crate::latex_read::escape_tex_text;
use crate::typst_read::{
    Node, SyntaxKind, call_of, find_all, label_name, markup_of, markup_text, parse_typst,
};

/// One Typst file made ready for pandoc.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    pub input: String,
    pub state: State,
}

/// What a piece is made of: markup or a content block, a string, an equation, nodes, or markup's
/// text.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PieceOf<'a> {
    Nothing,
    Text(&'a str),
    Nodes(&'a [Node]),
    Node(&'a Node),
}

impl<'a> From<Option<&'a Node>> for PieceOf<'a> {
    fn from(node: Option<&'a Node>) -> Self {
        node.map_or(Self::Nothing, Self::Node)
    }
}

/// One Typst file made ready for pandoc. The preamble's rules and definitions go into the facts
/// (the main file's, which a chapter's own add to); every house construct is held as a block or
/// a token.
pub(crate) fn prepare_typst(source: &str, ctx: &mut Ctx, file: &str) -> Prepared {
    let root = parse_typst(source);
    let mut st = State::new(file, std::sync::Arc::clone(root.source()));
    for error in find_all(&root, &mut |n, _| n.is(SyntaxKind::Error)) {
        let message = error.message.as_deref().unwrap_or("undefined");
        ctx.note(
            &st,
            error.text(),
            format!(
                "Typst reads this as an error ({message}), so it may not have come over as meant."
            ),
        );
    }
    // paragraph by paragraph, each one's place in pandoc's input and in the source kept for the
    // region markers
    let kids = &root.children;
    st.body_node = body_start(kids).map(|n| (n.start, n.end, n.kind));
    let mut body = String::new();
    let mut from = 0;
    for k in 0..=kids.len() {
        if k < kids.len() && !kids[k].is(SyntaxKind::Parbreak) {
            continue;
        }
        let part = &kids[from..k];
        let text = emit(part, &mut st, ctx, true);
        let mut words = part.iter().filter(|n| !n.is(SyntaxKind::Space));
        if let Some(first) = words.next() {
            st.paragraphs.push(Paragraph {
                start: body.len(),
                end: body.len() + text.len(),
                from: first.start,
                to: words.next_back().unwrap_or(first).end,
            });
        }
        body.push_str(&text);
        if let Some(parbreak) = kids.get(k) {
            body.push_str(parbreak.text());
        }
        from = k + 1;
    }
    // the title, which \maketitle and \hypersetup print
    if let Some(title) = ctx.facts.title.clone()
        && st.file == ctx.main
    {
        st.title_piece = Some(line_piece(&mut st, ctx, PieceOf::Text(&title)));
    }
    if st.file == ctx.main {
        st.header_piece = page_edge(ctx.facts.header.clone().as_ref(), &mut st, ctx);
        st.footer_piece = page_edge(ctx.facts.footer.clone().as_ref(), &mut st, ctx);
    }
    let mut input = body;
    input.push('\n');
    for (n, markup) in st.pieces.iter().enumerate() {
        let _ = write!(
            input,
            "\n\nSPXPIECESTART{n}\n\n{markup}\n\nSPXPIECEEND{n}\n"
        );
    }
    Prepared { input, state: st }
}

/// A page's header or footer as a piece, its page number LaTeX's, and where it stands.
fn page_edge(edge: Option<&Node>, st: &mut State, ctx: &mut Ctx) -> Option<(char, usize)> {
    let text = edge_markup(edge?)?;
    let root = parse_typst(trim(&text));
    let aligned = match &root.children[..] {
        [hash, call] if hash.is(SyntaxKind::Hash) => call_of(Some(call))
            .filter(|c| c.name.as_deref() == Some("align"))
            .and_then(|c| {
                let inside = c.bodies.first().copied().or(c.positional(1))?;
                let side = match c.positional(0)?.text() {
                    side if side.contains("right") || side.contains("end") => 'R',
                    side if side.contains("center") => 'C',
                    _ => 'L',
                };
                Some((side, edge_markup(inside)?))
            }),
        _ => None,
    };
    let (side, text) = aligned.unwrap_or(('L', text));
    let number = st.inline("\\thepage");
    let text = PAGE_NUMBER.replace_all(trim(&text), number.as_str());
    Some((side, line_piece(st, ctx, PieceOf::Text(&text))))
}

/// A piece of markup pandoc writes on its own, which its construct puts in its place: its number.
pub(crate) fn piece(st: &mut State, ctx: &mut Ctx, of: PieceOf<'_>) -> usize {
    let markup = match of {
        PieceOf::Nothing => String::new(),
        PieceOf::Text(text) => emit_text(text, st, ctx),
        PieceOf::Nodes(nodes) => emit(nodes, st, ctx, false),
        PieceOf::Node(node) => {
            if let Some(markup) = markup_of(Some(node)) {
                emit(&markup.children, st, ctx, false)
            } else if node.is(SyntaxKind::Str) {
                emit_text(&markup_text(Some(node)).unwrap_or_default(), st, ctx)
            } else if node.is(SyntaxKind::Equation) {
                maths(node, st, ctx)
            } else {
                emit_text(&format!("#{}", node.text()), st, ctx)
            }
        }
    };
    st.pieces.push(trim(&markup).to_owned());
    st.pieces.len() - 1
}

/// A [`piece`] that goes into a line of LaTeX: a cell, a caption or a title.
pub(crate) fn line_piece(st: &mut State, ctx: &mut Ctx, of: PieceOf<'_>) -> usize {
    let outer = std::mem::replace(&mut st.in_line, true);
    let n = piece(st, ctx, of);
    st.in_line = outer;
    n
}

/// Markup's text as pandoc's input, read with Typst's parser.
pub(crate) fn emit_text(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    emit(&parse_typst(text).children, st, ctx, false)
}

pub(crate) fn is_quiet(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Space
            | SyntaxKind::Parbreak
            | SyntaxKind::LineComment
            | SyntaxKind::BlockComment
            | SyntaxKind::Semicolon
    )
}

static APPENDIX: LazyLock<Regex> = LazyLock::new(|| re(r#"^"A"#));

/// Whether a heading rule's numbering is the appendix's, "A.1".
pub(crate) fn appendix_numbering(numbering: Option<&Node>) -> bool {
    APPENDIX.is_match(numbering.map_or("", Node::text))
}

/// A rule the body sets as it goes: a page's numbering alone, as a title page and the front
/// matter have it, or the appendix's.
fn body_rule(node: &Node) -> bool {
    if !node.is(SyntaxKind::SetRule) {
        return false;
    }
    let Some(rule) = set_rule(node) else {
        return false;
    };
    match rule.name.as_deref() {
        Some("page") => {
            !rule.args.is_empty()
                && rule
                    .args
                    .iter()
                    .all(|a| a.name.as_deref() == Some("numbering"))
        }
        Some("heading") => appendix_numbering(rule.named("numbering")),
        _ => false,
    }
}

/// The first node of a file's body: past the last rule or definition before its first text, so
/// the comments and the page numbering just before the text, as a title page has them, are the
/// body's. None for a file of definitions.
fn body_start(nodes: &[Node]) -> Option<&Node> {
    let mut after = 0;
    let mut k = 0;
    while k < nodes.len() {
        if is_quiet(nodes[k].kind) {
            k += 1;
            continue;
        }
        let Some(statement) = nodes
            .get(k + 1)
            .filter(|n| nodes[k].is(SyntaxKind::Hash) && is_statement(n.kind))
        else {
            break;
        };
        if !body_rule(statement) {
            after = k + 2;
        }
        k += 2;
    }
    while nodes.get(after).is_some_and(|n| {
        matches!(
            n.kind,
            SyntaxKind::Space | SyntaxKind::Parbreak | SyntaxKind::Semicolon
        )
    }) {
        after += 1;
    }
    nodes.get(after)
}

/// A comment on a line of its own as LaTeX: between paragraphs a block, inside one a line of it.
pub(crate) fn comment(text: &str, between: bool, st: &mut State) -> String {
    let latex = format!("% {text}");
    if between {
        st.block(Kind::Raw { latex })
    } else {
        st.comment(latex)
    }
}

/// A line comment's text, without its slashes.
pub(crate) fn comment_text(node: &Node) -> &str {
    let text = node.text();
    trim(text.strip_prefix("//").unwrap_or(text))
}

/// Whether a comment starts its line, with only space before it.
pub(crate) fn own_line(node: &Node) -> bool {
    let before = &node.source()[..node.start];
    let line = before.rfind('\n').map_or(0, |at| at + 1);
    before[line..].chars().all(|c| c == ' ' || c == '\t')
}

/// Whether a space or paragraph break ends a line; the edge of the markup does too.
fn breaks_line(node: Option<&Node>) -> bool {
    node.is_none_or(line_end)
}

/// Where a line of a title block or of pseudocode ends: a `\`, or the end of a source line.
pub(crate) fn line_end(node: &Node) -> bool {
    match node.kind {
        SyntaxKind::Linebreak | SyntaxKind::Parbreak => true,
        SyntaxKind::Space => node.text().contains('\n'),
        _ => false,
    }
}

/// Code in its line, with one backtick at each end, or as LaTeX when a backtick is in it.
fn code_in_line(raw: &Node, st: &mut State) -> String {
    let (_, code) = raw_parts(raw);
    if code.contains('`') {
        let code = escape_tex_text(&code).replace('`', "\\textasciigrave{}");
        st.inline(format!("\\texttt{{{code}}}"))
    } else {
        format!("`{code}`")
    }
}

/// A node with its own marks, `*…*` or `- …`, and the markup in it read.
fn within(node: &Node, st: &mut State, ctx: &mut Ctx) -> String {
    let mut out = String::new();
    for c in &node.children {
        if c.is(SyntaxKind::Markup) {
            out.push_str(&emit(&c.children, st, ctx, false));
        } else {
            out.push_str(c.text());
        }
    }
    out
}

/// How many characters are before a node on its line.
fn column(node: &Node) -> usize {
    let before = &node.source()[..node.start];
    before[before.rfind('\n').map_or(0, |at| at + 1)..]
        .chars()
        .count()
}

/// A list item's text, the lines after its first at least `by` in: a construct held as a paragraph of its own starts
/// its line, where it would end the item and the list.
fn indented(item: &str, by: usize) -> String {
    let mut lines = item.split('\n');
    let mut out = lines.next().unwrap_or("").to_owned();
    for line in lines {
        let has = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        out.push('\n');
        if has < by && has < line.chars().count() {
            out.push_str(&" ".repeat(by - has));
        }
        out.push_str(line);
    }
    out
}

/// Markup nodes as pandoc's input: each house construct held as a block or a token, the
/// document's own functions expanded, rules and comments taken out, everything else as written.
/// top: a file's own markup, where the statements before its first text are the preamble's facts.
pub(crate) fn emit(markup: &[Node], st: &mut State, ctx: &mut Ctx, top: bool) -> String {
    // a copy: the house \Call takes its arguments' text out of the nodes that follow it
    let mut nodes: Vec<Node> = markup.to_vec();
    let mut out = String::new();
    // where the text is, which is where units are typed
    let mut prose: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < nodes.len() {
        if top && st.is_body_node(&nodes[i]) {
            st.body = true;
        }
        match nodes[i].kind {
            SyntaxKind::Hash => {
                let (text, next) = embedded(&mut nodes, i, st, ctx, top);
                out.push_str(&text);
                i = next;
                continue;
            }
            SyntaxKind::Heading => {
                let (label, end) = label_after(&nodes, i + 1);
                let node = &nodes[i];
                let numbered = ctx.facts.heading_numbers;
                let title = node.children.iter().find(|c| c.is(SyntaxKind::Markup));
                let title = line_piece(st, ctx, title.into());
                let level = node.children.first().map(|m| m.text().len());
                out.push_str(&st.block(Block {
                    kind: Kind::Heading {
                        level,
                        numbered,
                        title,
                    },
                    label,
                    line: None,
                }));
                i = end;
                continue;
            }
            SyntaxKind::Equation => {
                // display maths: $ ... $ with a space inside each dollar, numbered as the
                // preamble says
                let node = &nodes[i];
                let kids = &node.children;
                let display = kids.get(1).is_some_and(|c| c.is(SyntaxKind::Space))
                    && kids.len() >= 2
                    && kids[kids.len() - 2].is(SyntaxKind::Space);
                if display {
                    let (label, end) = label_after(&nodes, i + 1);
                    let numbered = ctx.facts.equation_numbers;
                    let maths = piece(st, ctx, PieceOf::Node(node));
                    out.push_str(&st.inline_block(Block {
                        kind: Kind::Equation {
                            numbered,
                            tag: None,
                            maths,
                            aligned: is_aligned(node.text()),
                        },
                        label,
                        line: st.line_at(node),
                    }));
                    i = end;
                    continue;
                }
                out.push_str(&maths(node, st, ctx));
            }
            // code on lines of its own
            SyntaxKind::Raw
                if nodes[i].text().starts_with("```") && nodes[i].text().contains('\n') =>
            {
                if let Some(kind) = listing(&nodes[i], None, ctx) {
                    out.push_str(&st.inline_block(kind));
                }
            }
            // code in its line with more backticks than one, which pandoc takes for a block
            SyntaxKind::Raw if nodes[i].text().starts_with("```") => {
                out.push_str(&code_in_line(&nodes[i], st));
            }
            SyntaxKind::Ref => {
                let (run, and, next) = reference_run(&nodes, i);
                out.push_str(&references(&run, and, st, ctx));
                i = next;
                continue;
            }
            SyntaxKind::Text | SyntaxKind::Shorthand => {
                let text = nodes[i].text();
                prose.push((out.len(), out.len() + text.len()));
                out.push_str(text);
            }
            SyntaxKind::Strong | SyntaxKind::Emph => {
                out.push_str(&within(&nodes[i], st, ctx));
            }
            SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem => {
                let text = within(&nodes[i], st, ctx);
                out.push_str(&indented(&text, column(&nodes[i]) + 1));
            }
            SyntaxKind::LineComment => {
                // a comment on a line of its own in the body comes over as one; any other goes,
                // with its line
                let before = i.checked_sub(1).and_then(|k| nodes.get(k));
                let after = nodes.get(i + 1);
                let own = breaks_line(before) && breaks_line(after);
                let text = comment_text(&nodes[i]);
                if top && st.body && own && !text.is_empty() {
                    let between = before.is_none_or(|n| n.is(SyntaxKind::Parbreak))
                        || after.is_none_or(|n| n.is(SyntaxKind::Parbreak));
                    out.push_str(&comment(text, between, st));
                } else if let Some(after) = after.filter(|_| own) {
                    let rest = after.text();
                    out.push_str(rest.find('\n').map_or(rest, |at| &rest[at + 1..]));
                    i += 1;
                }
            }
            SyntaxKind::BlockComment => {}
            _ => out.push_str(nodes[i].text()),
        }
        i += 1;
    }
    units(&out, &prose, st, ctx)
}

static ALIGNED: LazyLock<Regex> = LazyLock::new(|| re(r"&|\\\s"));

/// Whether maths has lines or alignment of its own.
pub(crate) fn is_aligned(maths: &str) -> bool {
    ALIGNED.is_match(maths)
}

/// The label after a construct that ends before `nodes[k]`, past spaces, and the index just past
/// it (k when there is none).
pub(crate) fn label_after(nodes: &[Node], k: usize) -> (Option<String>, usize) {
    let mut j = k;
    while nodes.get(j).is_some_and(|n| n.is(SyntaxKind::Space)) {
        j += 1;
    }
    match label_name(nodes.get(j)) {
        Some(label) => (Some(label), j + 1),
        None => (None, k),
    }
}

/// Whether the expression from `nodes[i]` up to `nodes[end]` is a paragraph of its own.
pub(crate) fn alone(nodes: &[Node], i: usize, end: usize) -> bool {
    let quiet = |n: &Node| {
        matches!(
            n.kind,
            SyntaxKind::Space
                | SyntaxKind::LineComment
                | SyntaxKind::BlockComment
                | SyntaxKind::Semicolon
                | SyntaxKind::Label
        )
    };
    let before = nodes[..i.min(nodes.len())].iter().rev().find(|n| !quiet(n));
    let after = nodes.iter().skip(end).find(|n| !quiet(n));
    before.is_none_or(|n| n.is(SyntaxKind::Parbreak))
        && after.is_none_or(|n| n.is(SyntaxKind::Parbreak))
}

/// The run of references that starts at `nodes[i]`, `@a @b` and `@a and @b`, which become one
/// command: its references, whether an "and" joins any, and the index past it.
fn reference_run(nodes: &[Node], i: usize) -> (Vec<&Node>, bool, usize) {
    let is = |k: usize, kind| nodes.get(k).is_some_and(|n: &Node| n.is(kind));
    let mut run = vec![&nodes[i]];
    let mut and = false;
    let mut j = i + 1;
    loop {
        let mut k = j;
        if !is(k, SyntaxKind::Space) {
            break;
        }
        let word = is(k + 1, SyntaxKind::Text)
            && nodes[k + 1].text() == "and"
            && is(k + 2, SyntaxKind::Space);
        k += if word { 3 } else { 1 };
        if !is(k, SyntaxKind::Ref) {
            break;
        }
        and |= word;
        run.push(&nodes[k]);
        j = k + 1;
    }
    (run, and, j)
}

/// References and citations: @label as `\cref`, @key as `\parencite` with its page supplement, a
/// run of either as one command; a key no .bib file has is left out.
fn references(run: &[&Node], and: bool, st: &mut State, ctx: &mut Ctx) -> String {
    struct Part<'a> {
        name: &'a str,
        supplement: Option<&'a Node>,
    }
    let parts: Vec<Part<'_>> = run
        .iter()
        .map(|r| Part {
            name: r.children.first().map_or("", |m| &m.text()[1..]),
            supplement: r.children.iter().find(|c| c.is(SyntaxKind::ContentBlock)),
        })
        .collect();
    let names = |list: &[&Part<'_>]| list.iter().map(|p| p.name).collect::<Vec<_>>().join(",");
    let known: Vec<bool> = parts.iter().map(|p| ctx.has_label(p.name)).collect();
    if known.iter().all(|k| *k) {
        return st.inline(format!(
            "\\cref{{{}}}",
            names(&parts.iter().collect::<Vec<_>>())
        ));
    }
    if !known.iter().any(|k| *k) && !and {
        let cited: Vec<&Part<'_>> = parts
            .iter()
            .filter(|p| ctx.bib_keys.contains(p.name))
            .collect();
        ctx.cites_out
            .extend(cited.iter().map(|p| p.name.to_owned()));
        if cited.len() < parts.len() {
            let missing: Vec<&str> = parts
                .iter()
                .filter(|p| !ctx.bib_keys.contains(p.name))
                .map(|p| p.name)
                .collect();
            ctx.note(
                st,
                run[0].text(),
                format!(
                    "A citation of a key no .bib file has was left out: {}.",
                    missing.join(", ")
                ),
            );
        }
        if cited.is_empty() {
            return String::new();
        }
        // each source with its own page
        let paged = |p: &&Part<'_>| p.supplement.is_some_and(|s| s.text() != "[]");
        if cited.len() > 1 && cited.iter().any(paged) {
            let sources: Vec<_> = cited.iter().map(|p| (p.supplement, p.name)).collect();
            return citation("\\parencites", &sources, st, ctx);
        }
        let keys = names(&cited);
        return citation("\\parencite", &[(cited[0].supplement, &keys)], st, ctx);
    }
    // a run of both goes one at a time
    let first = st.inlines.len();
    let each: Vec<String> = parts
        .iter()
        .zip(&known)
        .map(|(p, known)| {
            if *known {
                return st.inline(format!("\\cref{{{}}}", p.name));
            }
            if !ctx.bib_keys.contains(p.name) {
                return st.inline(escape_tex_text(p.name));
            }
            ctx.cites_out.push(p.name.to_owned());
            citation("\\parencite", &[(p.supplement, p.name)], st, ctx)
        })
        .collect();
    let between = if and { " and " } else { " " };
    // one token, but where a page is pandoc's to write
    if st.inlines.len() == first + parts.len() {
        let run = st.inlines.split_off(first).join(between);
        return st.inline(run);
    }
    each.join(between)
}

/// A citation as pandoc's input: the command and its keys as tokens, each source's page between
/// them as markup, so pandoc writes what TeX would read as code (`&`, `%`).
pub(crate) fn citation(
    command: &str,
    sources: &[(Option<&Node>, &str)],
    st: &mut State,
    ctx: &mut Ctx,
) -> String {
    let mut out = String::new();
    let mut latex = command.to_owned();
    for (page, key) in sources {
        let page = page.and_then(|p| markup_text(Some(p))).unwrap_or_default();
        let page = trim(&page);
        let plain = |c: char| c.is_alphanumeric() || " .,:;()~-–".contains(c);
        if !page.is_empty() && page.chars().all(plain) {
            let _ = write!(latex, "[{page}]");
        } else if !page.is_empty() {
            // a bracket of its own would end the option
            let (open, close) = if page.contains(['[', ']']) {
                ("[{", "}]")
            } else {
                ("[", "]")
            };
            let open = st.inline(format!("{latex}{open}"));
            let text = emit_text(page, st, ctx);
            out.push_str(&open);
            out.push_str(&apart(&text));
            close.clone_into(&mut latex);
        }
        let _ = write!(latex, "{{{key}}}");
    }
    out + &st.inline(latex)
}

/// Text to stand between two tokens: `*` and `_` against a letter are only characters in Typst.
pub(crate) fn apart(text: &str) -> Cow<'_, str> {
    if text.starts_with(['*', '_']) || text.ends_with(['*', '_']) {
        Cow::Owned(format!("#[{text}]"))
    } else {
        Cow::Borrowed(text)
    }
}
