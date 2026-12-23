//! The facts of the preamble: what a Typst document's `#set`, `#show`, `#let` and `#import` say.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::jsre::re;
use super::state::{Ctx, State, rooted};
use crate::js::{fixed, trim};
use crate::typst_read::{
    Call, Node, SyntaxKind, args_of, call_of, callee_name, find_all, markup_of, markup_text,
    significant, string_of,
};

/// The statements, which change what follows rather than print anything.
pub(crate) fn is_statement(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::SetRule
            | SyntaxKind::ShowRule
            | SyntaxKind::LetBinding
            | SyntaxKind::ModuleImport
    )
}

/// The house definitions, which the LaTeX style has its own of.
const HOUSE: [&str; 7] = [
    "subfigure",
    "theorem-number",
    "theorem-like",
    "proof",
    "solution",
    "by-section",
    "accent",
];

/// What makes a function more than a template to fill in: scripting, and rules or definitions of
/// its own.
fn is_scripting(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Closure
            | SyntaxKind::LetBinding
            | SyntaxKind::SetRule
            | SyntaxKind::ShowRule
            | SyntaxKind::Contextual
            | SyntaxKind::Conditional
            | SyntaxKind::WhileLoop
            | SyntaxKind::ForLoop
            | SyntaxKind::CodeBlock
            | SyntaxKind::FuncReturn
            | SyntaxKind::LoopBreak
            | SyntaxKind::LoopContinue
            | SyntaxKind::DestructAssignment
            | SyntaxKind::ModuleImport
            | SyntaxKind::ModuleInclude
            | SyntaxKind::Spread
    )
}

/// Typst's own functions a document calls in its text; any other name may be a package's, when
/// one is imported with `*`.
const BUILT_IN: &[&str] = &[
    "align",
    "bibliography",
    "block",
    "box",
    "circle",
    "cite",
    "cmyk",
    "colbreak",
    "color",
    "columns",
    "context",
    "counter",
    "curve",
    "datetime",
    "ellipse",
    "emph",
    "emoji",
    "enum",
    "figure",
    "footnote",
    "grid",
    "h",
    "heading",
    "hide",
    "highlight",
    "image",
    "label",
    "layout",
    "line",
    "linebreak",
    "link",
    "list",
    "lorem",
    "lower",
    "luma",
    "math",
    "measure",
    "metadata",
    "move",
    "numbering",
    "outline",
    "overline",
    "pad",
    "pagebreak",
    "parbreak",
    "place",
    "polygon",
    "query",
    "quote",
    "raw",
    "rect",
    "ref",
    "repeat",
    "rgb",
    "rotate",
    "scale",
    "skew",
    "smallcaps",
    "square",
    "stack",
    "state",
    "str",
    "strike",
    "strong",
    "sub",
    "super",
    "sym",
    "table",
    "terms",
    "text",
    "title",
    "underline",
    "upper",
    "v",
];

/// A theorem-like environment the document defines: the name it prints and its amsthm style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Theorem {
    pub display: String,
    pub style: &'static str,
    pub numbered: bool,
}

/// A package the document imports: where from, the import as written, and the names it brings in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Package {
    pub from: String,
    pub text: String,
    pub names: Vec<String>,
}

/// A `#let` of the document's own. A simple one is a template to fill in, with no scripting,
/// packages or functions of its own that aren't, and no parameter it calls or takes a field of,
/// or a sink (`..items`) it does more with than pass on; Spectrum expands it where it is used.
#[derive(Debug, Clone)]
pub(crate) struct Definition {
    pub name: String,
    /// Its closure's parameters; None for a value.
    pub params: Option<Node>,
    pub body: Node,
    pub simple: bool,
}

/// The fact sheet, filled by the preamble's rules and definitions.
#[allow(clippy::struct_excessive_bools, reason = "the facts 2.8 kept")]
#[derive(Debug, Clone)]
pub(crate) struct Facts {
    pub title: Option<String>,
    pub author: Option<String>,
    pub paper: String,
    /// A page of its own size: `paperwidth=…` and `paperheight=…`.
    pub sheet: Vec<String>,
    pub margin: Option<String>,
    pub landscape: bool,
    pub two_columns: bool,
    /// What stands at the head and the foot of every page: its markup and the file it is in.
    pub header: Option<Node>,
    pub footer: Option<Node>,
    /// The page numbering's pattern; None for `numbering: none`.
    pub numbering: Option<String>,
    pub size: f64,
    pub lang: String,
    pub region: String,
    pub heading_numbers: bool,
    pub equation_numbers: bool,
    pub report: bool,
    pub by_section: bool,
    /// By name, in the order defined.
    pub theorems: Vec<(String, Theorem)>,
    /// Every definition as written, which goes with the pictures Typst compiles.
    pub definitions: Vec<String>,
    pub functions: HashMap<String, Definition>,
    pub packages: Vec<Package>,
}

impl Facts {
    /// The language and region, as `zh-HK`.
    pub(crate) fn language(&self) -> String {
        if self.region.is_empty() {
            self.lang.clone()
        } else {
            format!("{}-{}", self.lang, self.region.to_uppercase())
        }
    }
}

impl Default for Facts {
    fn default() -> Self {
        Self {
            title: None,
            author: None,
            paper: "a4".into(),
            sheet: Vec::new(),
            margin: None,
            landscape: false,
            two_columns: false,
            header: None,
            footer: None,
            numbering: Some("1".into()),
            size: 11.0,
            lang: "en".into(),
            region: "AU".into(),
            heading_numbers: true,
            equation_numbers: false,
            report: false,
            by_section: false,
            theorems: Vec::new(),
            definitions: Vec::new(),
            functions: HashMap::new(),
            packages: Vec::new(),
        }
    }
}

impl Facts {
    pub(crate) fn theorem(&self, name: &str) -> Option<&Theorem> {
        self.theorems
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t)
    }
}

/// An empty fact sheet.
pub(crate) fn typst_facts() -> Facts {
    Facts::default()
}

static LENGTH: LazyLock<Regex> = LazyLock::new(|| re(r"^\d*\.?\d+(?:mm|cm|pt|in|em)$"));
static FRACTION: LazyLock<Regex> = LazyLock::new(|| re(r"^\d*\.?\d+fr$"));
static SHARE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d*\.?\d+)%$"));

/// LaTeX's class or geometry option for a Typst paper, where it has one.
pub(crate) fn latex_paper(paper: &str) -> Option<String> {
    static SERIES: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:iso-)?([abc][0-6])$"));
    match paper {
        "us-letter" => Some("letterpaper".to_owned()),
        "us-legal" => Some("legalpaper".to_owned()),
        "us-executive" => Some("executivepaper".to_owned()),
        _ => match paper.strip_prefix("jis-b") {
            Some(n @ ("0" | "1" | "2" | "3" | "4" | "5" | "6")) => Some(format!("b{n}j")),
            _ => SERIES.captures(paper).map(|m| format!("{}paper", &m[1])),
        },
    }
}

/// A Typst length as TeX writes it: 25mm, 1.5cm, 12pt; 1fr as `\fill`.
pub(crate) fn tex_length(value: &str) -> Option<String> {
    let v = trim(value);
    if LENGTH.is_match(v) {
        return Some(v.to_owned());
    }
    if FRACTION.is_match(v) {
        return Some("\\fill".to_owned());
    }
    let share = SHARE.captures(v)?;
    let n: f64 = share[1].parse().unwrap_or(f64::NAN);
    Some(format!("{}\\linewidth", fixed(n / 100.0, 2)))
}

/// A set rule as a call: what it sets and its arguments. None for one that names nothing.
pub(crate) fn set_rule(node: &Node) -> Option<Call<'_>> {
    let callee = node
        .children
        .iter()
        .find(|c| matches!(c.kind, SyntaxKind::Ident | SyntaxKind::FieldAccess))?;
    let (args, bodies) = args_of(node.children.iter().find(|c| c.is(SyntaxKind::Args)));
    Some(Call {
        name: callee_name(Some(callee)),
        args,
        bodies,
        node,
    })
}

static PACKAGE_NAME: LazyLock<Regex> = LazyLock::new(|| re(r"^@[^/]+/([^:]+)"));

/// The names an import of a package brings in: the name it goes by, unless only items are taken,
/// and its items; `*` for all.
pub(crate) fn imported_names(node: &Node, from: &str) -> Vec<String> {
    let items = node.children.iter().find(|c| c.is(SyntaxKind::ImportItems));
    let star = node.children.iter().any(|c| c.is(SyntaxKind::Star));
    let own = match node.children.iter().position(|c| c.is(SyntaxKind::As)) {
        Some(at) => node.children[at + 1..]
            .iter()
            .find(|c| c.is(SyntaxKind::Ident))
            .map(|c| c.text().to_owned()),
        None if items.is_some() || star => None,
        None => PACKAGE_NAME.captures(from).map(|m| m[1].to_owned()),
    };
    let taken = items.map(significant).unwrap_or_default();
    let taken = taken
        .into_iter()
        .filter(|c| !c.is(SyntaxKind::Comma))
        .filter_map(|item| {
            find_all(item, &mut |n, _| n.is(SyntaxKind::Ident))
                .pop()
                .map(|n| n.text().to_owned())
        });
    own.into_iter()
        .chain(taken)
        .chain(star.then(|| "*".to_owned()))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The package a name (or the namespace before its dot) comes from, as its import has it.
pub(crate) fn package_of(name: Option<&str>, facts: &Facts) -> Option<String> {
    let head = name?.split('.').next().filter(|h| !h.is_empty())?;
    let brings = |p: &&Package, what: &str| p.names.iter().any(|n| n == what);
    if let Some(named) = facts.packages.iter().find(|p| brings(p, head)) {
        return Some(named.from.clone());
    }
    let known = BUILT_IN.contains(&head)
        || HOUSE.contains(&head)
        || facts.functions.contains_key(head)
        || facts.theorem(head).is_some();
    if known {
        return None;
    }
    facts
        .packages
        .iter()
        .find(|p| brings(p, "*"))
        .map(|p| p.from.clone())
}

/// The name a spread, `..items`, passes on: the sink of a function's parameters, or its use in a
/// call.
pub(crate) fn sink_name(node: &Node) -> Option<&str> {
    if !node.is(SyntaxKind::Spread) {
        return None;
    }
    node.children
        .iter()
        .find(|c| c.is(SyntaxKind::Ident))
        .map(Node::text)
}

/// An argument list's or an array's items, without its brackets and commas.
pub(crate) fn listed(node: &Node) -> Vec<&Node> {
    significant(node)
        .into_iter()
        .filter(|c| {
            !matches!(
                c.kind,
                SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::Comma
            )
        })
        .collect()
}

/// A `#let` of the document's own, or None for one that names nothing Spectrum can use.
fn definition_of(node: &Node, facts: &Facts) -> Option<Definition> {
    let parts = significant(node);
    let bound = parts.get(1).copied();
    let closure = bound.filter(|b| b.is(SyntaxKind::Closure));
    let name = match closure {
        Some(c) => c.children.first().filter(|n| n.is(SyntaxKind::Ident)),
        None => bound.filter(|b| b.is(SyntaxKind::Ident)),
    }
    .map(|n| n.text().to_owned())
    .filter(|n| !n.is_empty())?;
    if closure.is_none() && !node.children.iter().any(|c| c.is(SyntaxKind::Eq)) {
        return None;
    }
    let body = significant(closure.unwrap_or(node)).last().copied()?;
    let params = closure.and_then(|c| c.children.iter().find(|p| p.is(SyntaxKind::Params)));
    let list = params.map(listed).unwrap_or_default();
    let sink = list.last().and_then(|p| sink_name(p));
    let names: Vec<&str> = list
        .iter()
        .filter_map(|p| match p.kind {
            SyntaxKind::Named => p.children.first().map(Node::text),
            SyntaxKind::Spread => sink,
            _ => Some(p.text()),
        })
        .collect();
    let fits = list.iter().enumerate().all(|(k, p)| {
        matches!(p.kind, SyntaxKind::Ident | SyntaxKind::Named)
            || (k == list.len() - 1 && sink.is_some())
    });
    let more = find_all(body, &mut |n, parent| {
        let parent_is = |kind| parent.is_some_and(|p| p.is(kind));
        let passed_on = sink.is_some() && parent_is(SyntaxKind::Args) && sink_name(n) == sink;
        (is_scripting(n.kind) && !passed_on)
            || (matches!(n.kind, SyntaxKind::FieldAccess | SyntaxKind::FuncCall)
                && n.children
                    .first()
                    .is_some_and(|c| names.contains(&c.text())))
            || (n.is(SyntaxKind::Ident) && Some(n.text()) == sink && !parent_is(SyntaxKind::Spread))
            || (n.is(SyntaxKind::Ident)
                && (n.text() == name
                    || facts.functions.get(n.text()).is_some_and(|f| !f.simple)
                    || facts
                        .packages
                        .iter()
                        .any(|p| p.names.iter().any(|x| x == n.text()))))
    });
    Some(Definition {
        name,
        params: params.cloned(),
        body: body.clone(),
        simple: fits && more.is_empty(),
    })
}

static SIZE_PT: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d+(?:\.\d+)?)pt$"));
static BY_SECTION: LazyLock<Regex> = LazyLock::new(|| re(r"by-section"));
static CHAPTER: LazyLock<Regex> = LazyLock::new(|| re(r"supplement:\s*\[Chapter\]"));

fn is_none(node: &Node) -> bool {
    node.is(SyntaxKind::None)
}

static MARGINS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(?:\d*\.?\d+(?:mm|cm|pt|in|em)|auto|\((?:\s*(?:left|right|top|bottom|x|y|rest|inside|outside):\s*\d*\.?\d+(?:mm|cm|pt|in|em)\s*,?)+\s*\))$",
    )
});
/// The number of a page in its header or footer.
pub(super) static PAGE_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| re(r"#context\s+counter\(page\)\.display\([^()]*\)"));

/// A header or a footer as markup, a call as `#align(…)[…]`.
pub(super) fn edge_markup(node: &Node) -> Option<String> {
    if matches!(node.kind, SyntaxKind::FuncCall | SyntaxKind::Contextual) {
        return Some(format!("#{}", node.text()));
    }
    markup_text(Some(node))
}

/// A header or a footer the LaTeX can have: text, with nothing for Typst to work out but the page's
/// number.
fn is_plain(node: &Node) -> bool {
    edge_markup(node).is_some_and(|text| {
        let text = PAGE_NUMBER.replace_all(&text, "1");
        find_all(&crate::typst_read::parse_typst(&text), &mut |n, _| {
            is_scripting(n.kind)
                || call_of(Some(n)).is_some_and(|c| {
                    !matches!(
                        c.name.as_deref(),
                        Some("align" | "h" | "text" | "emph" | "strong" | "smallcaps" | "link")
                    )
                })
        })
        .is_empty()
    })
}

/// A set rule's arguments the LaTeX says nothing of, as written.
fn left_out(rule: &Call<'_>) -> Vec<String> {
    let written = |name: &str, v: &Node| match rule.name.as_deref().unwrap_or("") {
        "document" => matches!(name, "title" | "author"),
        "page" => match name {
            "paper" => string_of(Some(v)).is_some_and(|p| latex_paper(&p).is_some()),
            "margin" => MARGINS.is_match(v.text()),
            "columns" => matches!(v.text(), "1" | "2"),
            "flipped" => v.is(SyntaxKind::Bool),
            "numbering" => true,
            "header" | "footer" => {
                matches!(v.kind, SyntaxKind::None | SyntaxKind::Auto) || is_plain(v)
            }
            "width" | "height" => LENGTH.is_match(v.text()),
            _ => false,
        },
        "text" => match name {
            "size" => SIZE_PT.is_match(v.text()),
            "lang" | "region" | "number-width" => true,
            // Typst's own, and the fonts the house brings to Chinese
            "font" => v
                .text()
                .trim_start_matches('(')
                .starts_with("\"Libertinus Serif\""),
            _ => false,
        },
        "par" => name == "justify",
        "heading" => {
            name == "supplement"
                || (name == "numbering"
                    && (is_none(v)
                        || matches!(
                            v.text(),
                            "\"1\"" | "\"1.1\"" | "\"1.\"" | "\"1.1.\"" | "\"A.1\""
                        )))
        }
        "math.equation" => name == "numbering" && (is_none(v) || v.text().contains("(1")),
        "figure" => name == "numbering" && (v.text() == "\"1\"" || v.text().contains("(\"1.1\")")),
        "figure.caption" => name == "position",
        "bibliography" => matches!(name, "title" | "style"),
        "raw" => name == "tab-size",
        _ => false,
    };
    rule.args
        .iter()
        .filter_map(|a| {
            let value = a.value?;
            match a.name.as_deref() {
                Some(name) if written(name, value) => None,
                Some(name) => Some(format!("{name}: {}", value.text())),
                None => Some(value.text().to_owned()),
            }
        })
        .collect()
}

/// The show rules whose look the house LaTeX has by itself, as the house Typst writes them.
static WRITTEN_SHOWS: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"^show (?:heading\.where\(level: 1\): (?:set heading\(supplement: |it => pagebreak\(weak: true\) \+ it$",
        r"|it => \{ (?:counter\([^{}]*\)\.update\(0\) )+it \}$)",
        r#"|figure\.where\(kind: "theorem"\): it => align\(start, it\.body\)$"#,
        r#"|figure\.where\(kind: (?:table|raw|"algorithm")\): set (?:figure\.caption\(position: top\)|block\(breakable: true\))$"#,
        r"|figure: set block\(breakable: true\)$|table: set text\(number-width: ",
        r#"|figure\.caption\.where\(kind: "subfigure"\): |figure: it => \{ if it\.kind != "subfigure" "#,
        r"|ref: it => \{ let panel = it\.element |raw\.where\(block: true\): it => block\()"
    ))
});
static SPACES: LazyLock<Regex> = LazyLock::new(|| re(r"(?:\s+//.*|\s+)+"));

/// A set or show rule on one line, shortened.
fn shown(text: &str) -> String {
    let line = SPACES.replace_all(trim(text), " ");
    if line.chars().count() > 90 {
        format!("{}…", line.chars().take(89).collect::<String>())
    } else {
        line.into_owned()
    }
}

/// Notes what a set or show rule asks for that the LaTeX doesn't have. `in_body`: where only a page's
/// numbering and the appendix are read.
pub(crate) fn note_rule(node: &Node, in_body: bool, st: &State, ctx: &mut Ctx) {
    let text = if node.is(SyntaxKind::ShowRule) {
        let line = SPACES.replace_all(trim(node.text()), " ");
        if WRITTEN_SHOWS.is_match(&line) {
            return;
        }
        shown(&line)
    } else {
        let Some(rule) = set_rule(node) else { return };
        let mut left = left_out(&rule);
        if in_body {
            let page = rule.name.as_deref() == Some("page");
            left = rule
                .args
                .iter()
                .filter(|a| !(page && a.name.as_deref() == Some("numbering")))
                .filter_map(|a| {
                    let value = a.value?.text();
                    Some(
                        a.name
                            .as_ref()
                            .map_or_else(|| value.to_owned(), |n| format!("{n}: {value}")),
                    )
                })
                .collect();
        }
        if left.is_empty() {
            return;
        }
        shown(&format!(
            "set {}({})",
            rule.name.as_deref().unwrap_or_default(),
            left.join(", ")
        ))
    };
    ctx.note(
        st,
        node.text(),
        format!("The rule #{text} was left out: Spectrum doesn’t write it in LaTeX."),
    );
}

/// A `#set` read into the facts.
fn read_set(node: &Node, facts: &mut Facts) {
    let Some(rule) = set_rule(node) else { return };
    let value = |name: &str| rule.named(name);
    match rule.name.as_deref() {
        Some("document") => {
            if let Some(title) = value("title") {
                facts.title = markup_text(Some(title));
            }
            if let Some(author) = value("author") {
                facts.author = Some(string_of(Some(author)).unwrap_or_else(|| {
                    significant(author)
                        .into_iter()
                        .filter_map(|n| string_of(Some(n)))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ")
                }));
            }
        }
        Some("page") => {
            if let Some(paper) = string_of(value("paper")) {
                facts.paper = paper;
            }
            for (name, option) in [("width", "paperwidth"), ("height", "paperheight")] {
                if let Some(length) = value(name).filter(|v| LENGTH.is_match(v.text())) {
                    facts.sheet.retain(|s| !s.starts_with(option));
                    facts.sheet.push(format!("{option}={}", length.text()));
                }
            }
            if let Some(margin) = value("margin").filter(|m| MARGINS.is_match(m.text())) {
                facts.margin = Some(margin.text().to_owned()).filter(|m| m != "auto");
            }
            if let Some(columns) = value("columns") {
                facts.two_columns = columns.text() == "2";
            }
            if let Some(flipped) = value("flipped") {
                facts.landscape = flipped.text() == "true";
            }
            if let Some(header) = value("header") {
                facts.header = Some(header.clone()).filter(is_plain);
            }
            if let Some(numbering) = value("numbering") {
                facts.numbering = string_of(Some(numbering));
            }
            if let Some(footer) = value("footer") {
                facts.footer = Some(footer.clone()).filter(is_plain);
                if is_none(footer) {
                    facts.numbering = None;
                }
            }
        }
        Some("text") => {
            if let Some(size) = SIZE_PT.captures(value("size").map_or("", Node::text)) {
                facts.size = size[1].parse().unwrap_or(facts.size);
            }
            if let Some(lang) = string_of(value("lang")) {
                // the default region is English's
                if lang != "en" {
                    facts.region.clear();
                }
                facts.lang = lang;
            }
            if let Some(region) = value("region") {
                facts.region = string_of(Some(region)).unwrap_or_default();
            }
        }
        Some("heading") if value("numbering").is_some() => {
            facts.heading_numbers = !value("numbering").is_some_and(is_none);
        }
        Some(name @ ("math.equation" | "figure")) => {
            if name == "math.equation"
                && let Some(numbering) = value("numbering")
            {
                facts.equation_numbers = !is_none(numbering);
            }
            facts.by_section |= BY_SECTION.is_match(value("numbering").map_or("", Node::text));
        }
        _ => {}
    }
}

/// A `#let` read into the facts: a theorem-like environment, a house definition, or one of the
/// document's own.
fn read_let(node: &Node, file: &str, facts: &mut Facts) {
    let parts = significant(node);
    let bound = parts.get(1).copied().filter(|b| b.is(SyntaxKind::Ident));
    let like =
        call_of(parts.last().copied()).filter(|call| call.name.as_deref() == Some("theorem-like"));
    if let (Some(bound), Some(like)) = (bound, like) {
        let emph = |name: &str| like.named(name).is_some_and(|n| n.text() == "emph");
        let style = if emph("head-style") {
            "remark"
        } else if emph("body-style") {
            "plain"
        } else {
            "definition"
        };
        let display = markup_of(like.positional(0)).map_or(bound.text(), Node::text);
        let theorem = Theorem {
            display: display.to_owned(),
            style,
            numbered: !like.named("number").is_some_and(is_none),
        };
        match facts.theorems.iter_mut().find(|(n, _)| n == bound.text()) {
            Some(slot) => slot.1 = theorem,
            None => facts.theorems.push((bound.text().to_owned(), theorem)),
        }
        return;
    }
    let definition = definition_of(node, facts);
    if definition
        .as_ref()
        .is_some_and(|d| HOUSE.contains(&d.name.as_str()))
    {
        return;
    }
    // every definition goes with the pictures, which Typst compiles; the document's own are
    // expanded where they are used
    facts.definitions.push(format!("#{}", rooted(node, file)));
    if let Some(definition) = definition {
        facts.functions.insert(definition.name.clone(), definition);
    }
}

/// One `#set`, `#show`, `#let` or `#import` read into the facts.
pub(crate) fn read_statement(node: &Node, st: &State, ctx: &mut Ctx) {
    match node.kind {
        SyntaxKind::SetRule => {
            note_rule(node, false, st, ctx);
            read_set(node, &mut ctx.facts);
        }
        SyntaxKind::ShowRule => {
            if CHAPTER.is_match(node.text()) {
                ctx.facts.report = true;
            }
            // a template applied to the whole document, #show: conf.with(...), which LaTeX has
            // no counterpart of
            if significant(node)
                .get(1)
                .is_some_and(|n| n.is(SyntaxKind::Colon))
            {
                let first = trim(node.text().split('\n').next().unwrap_or(""));
                ctx.note(
                    st,
                    node.text(),
                    format!(
                        "The rule #{first} styles the whole document with a function, which was left out."
                    ),
                );
            } else {
                note_rule(node, false, st, ctx);
            }
        }
        SyntaxKind::ModuleImport => {
            let from = string_of(node.children.iter().find(|c| c.is(SyntaxKind::Str)));
            // a package, kept for the pictures, which Typst compiles with it
            if let Some(from) = from.filter(|f| f.starts_with('@')) {
                let names = imported_names(node, &from);
                ctx.facts.packages.push(Package {
                    from,
                    text: format!("#{}", node.text()),
                    names,
                });
            }
        }
        SyntaxKind::LetBinding => read_let(node, &st.file, &mut ctx.facts),
        _ => {}
    }
}
