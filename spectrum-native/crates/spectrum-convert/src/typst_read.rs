//! Reading Typst source with Typst's own parser, typst-syntax at the bundled Typst's version: 2.8's
//! `services/convert/typstRead.js` and its WebAssembly wrapper `native/typst-syntax`, now native.
//! It reads a `.typ` file exactly as Typst does, packages, semicolons and all, without evaluating
//! anything. Spans are byte offsets.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

pub(crate) use typst_syntax::SyntaxKind;
use typst_syntax::SyntaxNode;

/// A node of the syntax tree: its kind, where it is in its source, and its children. The tree is
/// lossless: the leaves' text, in order, is the source.
#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub kind: SyntaxKind,
    pub start: usize,
    pub end: usize,
    pub children: Vec<Node>,
    /// An error node's message.
    pub message: Option<String>,
    source: Arc<str>,
}

impl Node {
    /// The node's source text.
    pub(crate) fn text(&self) -> &str {
        &self.source[self.start..self.end]
    }

    /// The whole source the node is part of.
    pub(crate) fn source(&self) -> &Arc<str> {
        &self.source
    }

    pub(crate) fn is(&self, kind: SyntaxKind) -> bool {
        self.kind == kind
    }
}

/// The syntax tree of a Typst file, its root a Markup node.
pub(crate) fn parse_typst(source: &str) -> Node {
    let root = typst_syntax::parse(source);
    let source: Arc<str> = Arc::from(source);
    let mut at = 0;
    build(&root, &mut at, &source)
}

/// How deep the tree of a document Spectrum converts goes: some 60 content blocks inside each other. What walks the
/// tree calls itself at each level, on a worker's 2 MB stack.
const MAX_DEPTH: usize = 250;

/// Whether a Typst file nests deeper than [`MAX_DEPTH`], found without calling itself.
pub(crate) fn too_deep(source: &str) -> bool {
    let root = typst_syntax::parse(source);
    let mut open = vec![(&root, 0)];
    while let Some((node, depth)) = open.pop() {
        if depth > MAX_DEPTH {
            // dropping a tree goes down it too, so this one stays
            std::mem::forget(root);
            return true;
        }
        open.extend(node.children().map(|child| (child, depth + 1)));
    }
    false
}

fn build(node: &SyntaxNode, at: &mut usize, source: &Arc<str>) -> Node {
    let start = *at;
    let message = (node.kind() == SyntaxKind::Error)
        .then(|| {
            node.errors_and_warnings()
                .0
                .first()
                .map(|e| e.message.to_string())
        })
        .flatten();
    let children: Vec<Node> = node.children().map(|c| build(c, at, source)).collect();
    if children.is_empty() {
        *at += node.len();
    }
    Node {
        kind: node.kind(),
        start,
        end: *at,
        children,
        message,
        source: Arc::clone(source),
    }
}

/// A leaf made from part of another, as when a call's brackets end inside a text.
pub(crate) fn leaf(kind: SyntaxKind, source: &Arc<str>, start: usize, end: usize) -> Node {
    Node {
        kind,
        start,
        end,
        children: Vec::new(),
        message: None,
        source: Arc::clone(source),
    }
}

/// Spaces and comments.
pub(crate) fn is_trivia(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Space | SyntaxKind::LineComment | SyntaxKind::BlockComment
    )
}

/// A node's children without spaces and comments.
pub(crate) fn significant(node: &Node) -> Vec<&Node> {
    node.children
        .iter()
        .filter(|c| !is_trivia(c.kind))
        .collect()
}

/// The markup a content block holds, or a Markup node itself; None for anything else.
pub(crate) fn markup_of(node: Option<&Node>) -> Option<&Node> {
    let node = node?;
    match node.kind {
        SyntaxKind::ContentBlock => node.children.iter().find(|c| c.is(SyntaxKind::Markup)),
        SyntaxKind::Markup => Some(node),
        _ => None,
    }
}

/// The dotted name of what a call calls: figure, math.equation, table.hline; None for anything
/// else (a method call).
pub(crate) fn callee_name(node: Option<&Node>) -> Option<String> {
    let node = node?;
    match node.kind {
        SyntaxKind::Ident => Some(node.text().to_owned()),
        SyntaxKind::FieldAccess => {
            let head = callee_name(node.children.first())?;
            let field = node.children.get(2)?;
            Some(format!("{head}.{}", field.text()))
        }
        _ => None,
    }
}

/// One argument of a call: its name (None for a positional one) and its value.
#[derive(Debug, Clone)]
pub(crate) struct CallArg<'a> {
    pub name: Option<String>,
    pub value: Option<&'a Node>,
}

/// A call: what it calls (by name), its arguments, the content blocks after its parentheses, and itself.
#[derive(Debug, Clone)]
pub(crate) struct Call<'a> {
    pub name: Option<String>,
    pub args: Vec<CallArg<'a>>,
    pub bodies: Vec<&'a Node>,
    pub node: &'a Node,
}

/// An argument list's arguments and trailing content blocks.
pub(crate) fn args_of(list: Option<&Node>) -> (Vec<CallArg<'_>>, Vec<&Node>) {
    let mut args = Vec::new();
    let mut bodies = Vec::new();
    let mut inside = false;
    for a in list.map(|l| l.children.as_slice()).unwrap_or_default() {
        match a.kind {
            SyntaxKind::LeftParen => inside = true,
            SyntaxKind::RightParen => inside = false,
            SyntaxKind::ContentBlock if !inside => bodies.push(a),
            SyntaxKind::Named => args.push(CallArg {
                name: a.children.first().map(|n| n.text().to_owned()),
                value: significant(a).get(2).copied(),
            }),
            kind if !is_trivia(kind) && kind != SyntaxKind::Comma => args.push(CallArg {
                name: None,
                value: Some(a),
            }),
            _ => {}
        }
    }
    (args, bodies)
}

/// A call, or None when node isn't one.
pub(crate) fn call_of(node: Option<&Node>) -> Option<Call<'_>> {
    let node = node?;
    if node.kind != SyntaxKind::FuncCall {
        return None;
    }
    let callee = node.children.first()?;
    let (args, bodies) = args_of(node.children.get(1));
    Some(Call {
        name: callee_name(Some(callee)),
        args,
        bodies,
        node,
    })
}

impl<'a> Call<'a> {
    /// A named argument's value.
    pub(crate) fn named(&self, name: &str) -> Option<&'a Node> {
        self.args
            .iter()
            .find(|a| a.name.as_deref() == Some(name))
            .and_then(|a| a.value)
    }

    /// The n-th positional argument's value.
    pub(crate) fn positional(&self, n: usize) -> Option<&'a Node> {
        self.args
            .iter()
            .filter(|a| a.name.is_none())
            .nth(n)
            .and_then(|a| a.value)
    }
}

/// A string literal's text, or None.
pub(crate) fn string_of(node: Option<&Node>) -> Option<String> {
    let node = node?;
    if node.kind != SyntaxKind::Str {
        return None;
    }
    let text = node.text();
    let inner = text.get(1..text.len().saturating_sub(1)).unwrap_or("");
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') if chars.peek() == Some(&'{') => {
                chars.next();
                let hex: String = chars.by_ref().take_while(|&h| h != '}').collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(ch) => out.push(ch),
                    None => {
                        let _ = write!(out, "u{{{hex}}}");
                    }
                }
            }
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    Some(out)
}

/// A content block's markup as text, or a string as markup with Typst's special characters
/// escaped; None otherwise.
pub(crate) fn markup_text(node: Option<&Node>) -> Option<String> {
    if let Some(markup) = markup_of(node) {
        return Some(markup.text().to_owned());
    }
    let string = string_of(node)?;
    let mut out = String::with_capacity(string.len());
    for c in string.chars() {
        if matches!(
            c,
            '\\' | '#' | '*' | '_' | '$' | '@' | '<' | '`' | '[' | ']' | '~'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    Some(out)
}

/// A label's name, without its brackets.
pub(crate) fn label_name(node: Option<&Node>) -> Option<String> {
    let node = node?;
    if node.kind != SyntaxKind::Label {
        return None;
    }
    let text = node.text();
    Some(
        text.get(1..text.len().saturating_sub(1))
            .unwrap_or("")
            .to_owned(),
    )
}

/// Every node under node, depth first, for which keep(node, parent) holds.
pub(crate) fn find_all<'a>(
    node: &'a Node,
    keep: &mut impl FnMut(&'a Node, Option<&'a Node>) -> bool,
) -> Vec<&'a Node> {
    let mut out = Vec::new();
    walk(node, None, keep, &mut out);
    out
}

fn walk<'a>(
    node: &'a Node,
    parent: Option<&'a Node>,
    keep: &mut impl FnMut(&'a Node, Option<&'a Node>) -> bool,
    out: &mut Vec<&'a Node>,
) {
    if keep(node, parent) {
        out.push(node);
    }
    for child in &node.children {
        walk(child, Some(node), keep, out);
    }
}

/// The end (just past) of the expression embedded at the `#` at i in a Typst file's text, as
/// Typst's parser reads it, with the `;` that ends it; i + 1 when none starts there.
pub(crate) fn expression_end(source: &str, i: usize) -> usize {
    expression_ends(&parse_typst(source))
        .get(&i)
        .copied()
        .unwrap_or(i + 1)
}

/// [`expression_end`] of every `#` in a tree, by where the `#` is.
pub(crate) fn expression_ends(root: &Node) -> HashMap<usize, usize> {
    let mut ends = HashMap::new();
    find_all(root, &mut |parent, _| {
        for (k, n) in parent.children.iter().enumerate() {
            if n.kind == SyntaxKind::Hash
                && let Some(next) = parent.children.get(k + 1)
            {
                let end = match parent.children.get(k + 2) {
                    Some(semi) if semi.kind == SyntaxKind::Semicolon => semi.end,
                    _ => next.end,
                };
                ends.insert(n.start, end);
            }
        }
        false
    });
    ends
}

/// What a Typst file names and brings in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Uses {
    /// Each `<name>` in markup.
    pub labels: Vec<String>,
    /// Each `@name`, reference or citation.
    pub at: Vec<String>,
    /// The targets of `#ref`.
    pub refs: Vec<String>,
    /// The keys of `#cite`.
    pub cites: Vec<String>,
    /// The files it `#include`s, as written.
    pub includes: Vec<String>,
    /// The local files it `#import`s, as written.
    pub imports: Vec<String>,
    /// Its bibliography's files and style.
    pub bibliography: Option<Bibliography>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Bibliography {
    /// As written; none when it isn't text, such as a variable's name.
    pub paths: Vec<String>,
    pub style: Option<String>,
}

/// What a Typst file names and brings in: its labels, its @references, the targets of `#ref` and
/// the keys of `#cite`, the files it includes and imports, and its bibliography.
pub(crate) fn typst_uses(source: &str) -> Uses {
    let root = parse_typst(source);
    let in_markup = |parent: Option<&Node>| parent.is_some_and(|p| p.is(SyntaxKind::Markup));
    let calls: Vec<Call<'_>> = find_all(&root, &mut |n, p| {
        n.is(SyntaxKind::FuncCall) && in_markup(p)
    })
    .into_iter()
    .filter_map(|n| call_of(Some(n)))
    .collect();
    let target = |call: &Call<'_>| {
        let first = call.positional(0);
        label_name(first).or_else(|| {
            let inner = call_of(first)?;
            if inner.name.as_deref() == Some("label") {
                string_of(inner.positional(0))
            } else {
                None
            }
        })
    };
    let named = |name: &str| -> Vec<String> {
        calls
            .iter()
            .filter(|c| c.name.as_deref() == Some(name))
            .filter_map(target)
            .collect()
    };
    let str_child = |n: &Node| string_of(n.children.iter().find(|c| c.is(SyntaxKind::Str)));
    Uses {
        labels: find_all(&root, &mut |n, p| n.is(SyntaxKind::Label) && in_markup(p))
            .into_iter()
            .filter_map(|n| label_name(Some(n)))
            .collect(),
        at: find_all(&root, &mut |n, _| n.is(SyntaxKind::RefMarker))
            .into_iter()
            .map(|n| n.text()[1..].to_owned())
            .collect(),
        refs: named("ref"),
        cites: named("cite"),
        includes: find_all(&root, &mut |n, p| {
            n.is(SyntaxKind::ModuleInclude) && in_markup(p)
        })
        .into_iter()
        .filter_map(str_child)
        .filter(|s| !s.is_empty())
        .collect(),
        imports: find_all(&root, &mut |n, _| n.is(SyntaxKind::ModuleImport))
            .into_iter()
            .filter_map(str_child)
            .filter(|s| !s.is_empty() && !s.starts_with('@'))
            .collect(),
        bibliography: calls
            .iter()
            .find(|c| c.name.as_deref() == Some("bibliography"))
            .map(|c| Bibliography {
                paths: match c.positional(0) {
                    Some(files) if files.is(SyntaxKind::Array) => files
                        .children
                        .iter()
                        .filter_map(|n| string_of(Some(n)))
                        .collect(),
                    file => string_of(file).into_iter().collect(),
                },
                style: string_of(c.named("style")),
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2.8's convert.test.js: 'Typst reading: Typst's own parser, a call's arguments, and what a
    // file names and uses'
    #[test]
    fn typsts_own_parser_a_calls_arguments_and_what_a_file_uses() {
        let text = "#figure(image(\"/a.png\", width: 50%), // a comment\n  caption: [See @fig:b, \"quoted\".]) <fig:a> 4.7~kΩ 🙂 #set text(red); after";
        let root = parse_typst(text);
        let leaves: String = find_all(&root, &mut |n, _| n.children.is_empty())
            .iter()
            .map(|n| n.text())
            .collect();
        assert_eq!(leaves, text, "every character in one leaf, wide ones too");
        let call = call_of(root.children.get(1)).unwrap();
        assert_eq!(call.name.as_deref(), Some("figure"));
        let args: Vec<(Option<String>, &str)> = call
            .args
            .iter()
            .map(|a| (a.name.clone(), a.value.unwrap().text()))
            .collect();
        assert_eq!(
            args,
            vec![
                (None, "image(\"/a.png\", width: 50%)"),
                (Some("caption".into()), "[See @fig:b, \"quoted\".]")
            ]
        );
        let kinds: Vec<SyntaxKind> = root.children[root.children.len() - 4..]
            .iter()
            .map(|n| n.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                SyntaxKind::SetRule,
                SyntaxKind::Semicolon,
                SyntaxKind::Space,
                SyntaxKind::Text
            ],
            "a statement ends at its semicolon"
        );
        let uses = typst_uses(
            "#import \"/style.typ\": *\n= A <sec:a>\nSee @sec:a and @Knuth1984[p.~4], not `@sec:b` // or @sec:c\n#cite(<Lamport1994>, form: \"prose\") #ref(<sec:a>)\n#figure(include \"/diagrams/x.typ\") #include \"chapters/b.typ\"\n#bibliography(\"refs.bib\", style: \"apa\")",
        );
        assert_eq!(uses.labels, vec!["sec:a"]);
        assert_eq!(uses.at, vec!["sec:a", "Knuth1984"]);
        assert_eq!(uses.refs, vec!["sec:a"]);
        assert_eq!(uses.cites, vec!["Lamport1994"]);
        assert_eq!(uses.includes, vec!["chapters/b.typ"]);
        assert_eq!(uses.imports, vec!["/style.typ"]);
        assert_eq!(
            uses.bibliography,
            Some(Bibliography {
                paths: vec!["refs.bib".into()],
                style: Some("apa".into())
            })
        );
    }

    #[test]
    fn an_expressions_end_takes_its_semicolon() {
        let text = "a #set text(red); b #f(x)[y] c";
        assert_eq!(&text[2..expression_end(text, 2)], "#set text(red);");
        let at = text.find("#f").unwrap();
        assert_eq!(&text[at..expression_end(text, at)], "#f(x)[y]");
        assert_eq!(expression_end(text, 0), 1, "no expression there");
        let root = parse_typst("#\"a\\u{1F600}\\n[\"");
        assert_eq!(string_of(root.children.get(1)).as_deref(), Some("a😀\n["));
        assert_eq!(
            markup_text(root.children.get(1)).as_deref(),
            Some("a😀\n\\[")
        );
    }
}
