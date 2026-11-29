//! Which packages and TikZ libraries a document loads, and adding the ones a new figure, table or
//! snippet needs: a port of 2.8.1's `editor/preamble.ts`, offsets in bytes.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

#[allow(
    clippy::unwrap_used,
    reason = "constant patterns, checked by the tests"
)]
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

static LOAD: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\(?:usepackage|RequirePackage)\s*(?:\[[^\]]*\]\s*)?\{([^}]+)\}"));
static LIBRARY: LazyLock<Regex> = LazyLock::new(|| re(r"\\usetikzlibrary\s*\{([^}]+)\}"));
static INPUT: LazyLock<Regex> = LazyLock::new(|| re(r"\\(?:input|include|subfile)\s*\{([^}]+)\}"));
static PACKAGE_LINE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\s*\\(?:usepackage|RequirePackage|usetikzlibrary)\b"));
static LOAD_LINE: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\\(?:usepackage|RequirePackage)\b"));
static BEGIN_DOCUMENT: LazyLock<Regex> = LazyLock::new(|| re(r"\\begin\s*\{document\}"));
static DOCUMENT_CLASS: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\documentclass\s*(?:\[[^\]]*\]\s*)?\{[^}]*\}"));
static OWN_SUBFIGURE: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^[ \t]*#let\s+subfigure\b"));
static IMPORTED_SUBFIGURE: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?m)^[ \t]*#import\s+"[^"@]+"\s*:\s*(?:\*|.*\bsubfigure\b)"#));
static TYPST_RULE: LazyLock<Regex> = LazyLock::new(|| re(r"^#(?:set|show|let|import)\b"));

/// Comments become spaces of the same length, so positions still match the source. `\%` isn't a
/// comment; a `%` after `\\` is.
fn blank_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for (i, line) in src.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let bytes = line.as_bytes();
        let mut slashes = 0;
        let mut cut = None;
        for (j, &b) in bytes.iter().enumerate() {
            if b == b'%' && slashes % 2 == 0 {
                cut = Some(j);
                break;
            }
            slashes = if b == b'\\' { slashes + 1 } else { 0 };
        }
        match cut {
            Some(j) => {
                out.push_str(&line[..j]);
                out.extend(std::iter::repeat_n(' ', line.len() - j));
            }
            None => out.push_str(line),
        }
    }
    out
}

/// What comes before `\begin{document}`, the only place packages load. All of it when there's none.
pub fn preamble_of(src: &str) -> &str {
    BEGIN_DOCUMENT
        .find(&blank_comments(src))
        .map_or(src, |m| &src[..m.start()])
}

fn loaded(source: &str, re: &Regex) -> BTreeSet<String> {
    re.captures_iter(&blank_comments(source))
        .flat_map(|c| {
            c[1].split(',')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Packages loaded with `\usepackage` or `\RequirePackage`: options and comma lists too,
/// commented-out lines not.
pub fn loaded_packages(source: &str) -> BTreeSet<String> {
    loaded(source, &LOAD)
}

/// TikZ libraries loaded with `\usetikzlibrary`, comma lists too, commented-out lines not.
pub fn loaded_libraries(source: &str) -> BTreeSet<String> {
    loaded(source, &LIBRARY)
}

/// The order packages load in (2.8's `docs/LATEX_STYLE.md`): references, page, maths, figures and
/// tables, code, then links. A package added goes into its place among the ones loaded already.
pub const PACKAGE_ORDER: [&str; 38] = [
    "csquotes",
    "biblatex",
    "xurl",
    "geometry",
    "parskip",
    "setspace",
    "babel",
    "iftex",
    "fontenc",
    "lmodern",
    "microtype",
    "amsmath",
    "amssymb",
    "mathtools",
    "amsthm",
    "graphicx",
    "subcaption",
    "float",
    "booktabs",
    "tabularx",
    "xltabular",
    "siunitx",
    "multirow",
    "makecell",
    "threeparttable",
    "tikz",
    "pgfplots",
    "pgfplotstable",
    "circuitikz",
    "tikz-cd",
    "xcolor",
    "listings",
    "algorithm",
    "algpseudocode",
    "hyperref",
    "cleveref",
    // not in 2.8's list; kept last so they never move the others
    "standalone",
    "makeidx",
];

fn rank_of(name: &str) -> Option<usize> {
    PACKAGE_ORDER.iter().position(|p| *p == name)
}

/// What adding packages did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageEdit {
    pub source: String,
    pub added: Vec<String>,
    /// Nothing was added because the source has no `\begin{document}`.
    pub no_document: bool,
}

/// Adds a `\usepackage{…}` line for each package the source doesn't load yet, in its place in
/// [`PACKAGE_ORDER`]: before the first package loaded that comes after it (above that package's
/// comment heading and the blank line over it). When none does, or the document's own order
/// doesn't allow it, or the package isn't in the order, after the last `\usepackage` line; with
/// none, just before `\begin{document}`. `first`: on the line after `\documentclass` instead.
pub fn add_packages(source: &str, packages: &[&str], first: bool) -> PackageEdit {
    let have = loaded_packages(preamble_of(source));
    let mut wanted: Vec<&str> = Vec::new();
    for p in packages {
        if !have.contains(*p) && !wanted.contains(p) {
            wanted.push(p);
        }
    }
    if first || wanted.is_empty() {
        let lines: Vec<String> = wanted
            .iter()
            .map(|p| format!("\\usepackage{{{p}}}"))
            .collect();
        return add_lines(source, &wanted, &lines, first);
    }
    // known packages first, in order, so each one placed is there for the next to line up against
    let mut ordered: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|p| rank_of(p).is_some())
        .collect();
    ordered.sort_by_key(|p| rank_of(p));
    ordered.extend(wanted.iter().copied().filter(|p| rank_of(p).is_none()));
    let mut result = source.to_owned();
    for name in ordered {
        let placed = place_package(&result, name);
        if placed.no_document {
            return PackageEdit {
                source: source.to_owned(),
                added: Vec::new(),
                no_document: true,
            };
        }
        result = placed.source;
    }
    PackageEdit {
        source: result,
        added: wanted.iter().map(|p| (*p).to_owned()).collect(),
        no_document: false,
    }
}

struct PackageLine {
    start: usize,
    end: usize,
    ranks: Vec<usize>,
    text: String,
}

/// The preamble's own `\usepackage` and `\RequirePackage` lines.
fn package_lines(source: &str) -> Vec<PackageLine> {
    let blank = blank_comments(preamble_of(source));
    let mut found = Vec::new();
    let mut start = 0;
    while start < blank.len() {
        let end = blank[start..].find('\n').map_or(blank.len(), |i| start + i);
        let text = &blank[start..end];
        // a whole line that loads packages, not a one-line preamble with \documentclass on it
        if LOAD_LINE.is_match(text) && !DOCUMENT_CLASS.is_match(text) {
            let ranks = loaded_packages(text)
                .iter()
                .filter_map(|n| rank_of(n))
                .collect();
            found.push(PackageLine {
                start,
                end,
                ranks,
                text: text.to_owned(),
            });
        }
        start = end + 1;
    }
    found
}

fn indent_of(text: &str) -> &str {
    &text[..text.len() - text.trim_start_matches([' ', '\t']).len()]
}

fn place_package(source: &str, name: &str) -> PackageEdit {
    let lines = package_lines(source);
    let line = format!("\\usepackage{{{name}}}");
    let Some(last) = lines.last() else {
        return add_lines(source, &[name], &[line], false);
    };
    let insert_at = |at: usize, reference: &PackageLine| {
        let at = at.min(source.len());
        PackageEdit {
            source: format!(
                "{}{}{line}\n{}",
                &source[..at],
                indent_of(&reference.text),
                &source[at..]
            ),
            added: vec![name.to_owned()],
            no_document: false,
        }
    };
    let Some(rank) = rank_of(name) else {
        return insert_at(last.end + 1, last);
    };
    let next = lines.iter().position(|l| l.ranks.iter().any(|r| *r > rank));
    // a package before the next one, but loaded after it, means the document's order isn't the guide's
    let earlier = lines
        .iter()
        .rposition(|l| l.ranks.iter().any(|r| *r < rank));
    let Some(next) = next.filter(|n| earlier.is_none_or(|e| e <= *n)) else {
        return insert_at(last.end + 1, last);
    };
    // up over the next package's comment heading and the blank lines above it, but not past the
    // package before it
    let blank = blank_comments(source);
    let mut at = lines[next].start;
    let floor = match earlier {
        Some(e) => lines[e].end + 1,
        None => DOCUMENT_CLASS.find(&blank).map_or(0, |m| m.start()),
    };
    let comment = |line: &str| line.trim_start().starts_with('%');
    let empty = |line: &str| line.trim().is_empty();
    for skip in [&comment as &dyn Fn(&str) -> bool, &empty] {
        while at > floor && at >= 2 {
            let prev = source[..at - 1].rfind('\n').map_or(0, |i| i + 1);
            if prev < floor || !skip(&source[prev..at - 1]) {
                break;
            }
            at = prev;
        }
    }
    insert_at(at, &lines[next])
}

/// Adds a `\usetikzlibrary{…}` line for the libraries the source doesn't load yet.
pub fn add_libraries(source: &str, libraries: &[&str]) -> PackageEdit {
    let have = loaded_libraries(preamble_of(source));
    let mut wanted: Vec<&str> = Vec::new();
    for l in libraries {
        if !have.contains(*l) && !wanted.contains(l) {
            wanted.push(l);
        }
    }
    let lines = if wanted.is_empty() {
        Vec::new()
    } else {
        vec![format!("\\usetikzlibrary{{{}}}", wanted.join(","))]
    };
    add_lines(source, &wanted, &lines, false)
}

fn add_lines(source: &str, added: &[&str], lines: &[String], first: bool) -> PackageEdit {
    let unchanged = |no_document| PackageEdit {
        source: source.to_owned(),
        added: Vec::new(),
        no_document,
    };
    if lines.is_empty() {
        return unchanged(false);
    }
    let blank = blank_comments(source);
    let Some(begin) = BEGIN_DOCUMENT.find(&blank).map(|m| m.start()) else {
        return unchanged(true);
    };
    let done = |at: usize, insert: String| PackageEdit {
        source: format!("{}{insert}{}", &source[..at], &source[at..]),
        added: added.iter().map(|a| (*a).to_owned()).collect(),
        no_document: false,
    };
    let joined = |indent: &str| -> String {
        lines
            .iter()
            .map(|l| [indent, l.as_str(), "\n"].concat())
            .collect()
    };
    if first
        && let Some(class) = DOCUMENT_CLASS.find(&blank[..begin])
        && let Some(class_end) = blank[class.end()..].find('\n').map(|i| class.end() + i)
        && class_end < begin
    {
        return done(class_end + 1, joined(""));
    }
    let mut at = blank[..begin].rfind('\n').map_or(0, |i| i + 1);
    // a one-line preamble (\documentclass{article}\begin{document})
    if !blank[at..begin].trim().is_empty() {
        return done(begin, format!("\n{}", joined("")));
    }
    let mut reference = at;
    // walk back over blank lines; a \usepackage line there takes the new lines after it
    let mut end = at;
    while end > 0 {
        let start = if end >= 2 {
            blank[..end - 1].rfind('\n').map_or(0, |i| i + 1)
        } else {
            0
        };
        let line = &blank[start..end - 1];
        if line.trim().is_empty() {
            end = start;
            continue;
        }
        if PACKAGE_LINE.is_match(line) {
            at = end;
            reference = start;
        }
        break;
    }
    done(at, joined(indent_of(&source[reference..])))
}

/// The one change that turns `before` into `after`: what lies between their common start and end.
pub fn change_between(before: &str, after: &str) -> (std::ops::Range<usize>, String) {
    let (a, b) = (before.as_bytes(), after.as_bytes());
    let mut from = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !before.is_char_boundary(from) || !after.is_char_boundary(from) {
        from -= 1;
    }
    let mut same = a[from..]
        .iter()
        .rev()
        .zip(b[from..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    while !before.is_char_boundary(a.len() - same) || !after.is_char_boundary(b.len() - same) {
        same -= 1;
    }
    (from..a.len() - same, after[from..b.len() - same].to_owned())
}

/// Packages (or, with `libraries`, TikZ libraries) the main file and the `.tex` files its preamble
/// pulls in (`\input`) load. A name is looked up from the main file's folder first, then the
/// project root. `read` gives a project file's text.
pub fn preamble_inputs<S: std::hash::BuildHasher>(
    main: &Path,
    files: &HashSet<PathBuf, S>,
    libraries: bool,
    mut read: impl FnMut(&Path) -> Option<String>,
) -> BTreeSet<String> {
    let dir = main.parent().unwrap_or(Path::new(""));
    let mut names = BTreeSet::new();
    let mut queue = vec![main.to_path_buf()];
    let mut ix = 0;
    while ix < queue.len() {
        let path = queue[ix].clone();
        ix += 1;
        let whole = read(&path).unwrap_or_default();
        let src = if ix == 1 { preamble_of(&whole) } else { &whole };
        names.extend(if libraries {
            loaded_libraries(src)
        } else {
            loaded_packages(src)
        });
        for c in INPUT.captures_iter(&blank_comments(src)) {
            let name = c[1].trim();
            let name = name.strip_prefix("./").unwrap_or(name);
            let stem = if name.to_ascii_lowercase().ends_with(".tex") {
                &name[..name.len() - 4]
            } else {
                name
            };
            let name = format!("{stem}.tex");
            if let Some(hit) = [dir.join(&name), PathBuf::from(&name)]
                .into_iter()
                .find(|p| files.contains(p))
                && !queue.contains(&hit)
            {
                queue.push(hit);
            }
        }
    }
    names
}

/// The house sub-figure rules and definition, as 2.8's `docs/TYPST_STYLE.md` writes them.
pub const TYPST_SUBFIGURE: &str = r#"#show figure.caption.where(kind: "subfigure"): it => [#context it.counter.display(it.numbering) #it.body] // a panel's caption: (a) Measured output.
#show figure: it => {                           // each figure starts its panels again at (a)
  if it.kind != "subfigure" { counter(figure.where(kind: "subfigure")).update(0) }
  it
}
#show ref: it => {                              // a reference to a panel reads Figure 1a
  let panel = it.element
  if panel == none or panel.func() != figure or panel.kind != "subfigure" { return it }
  let parent = query(figure.where(kind: image).before(panel.location())).last()
  let number = parent.counter.display(parent.numbering, at: parent.location())
  link(panel.location(), [Figure~#number#numbering("a", ..panel.counter.at(panel.location()))])
}

// A panel of a figure: #subfigure(image(...), caption: [...]) <fig:name>, numbered (a), (b), ...
#let subfigure = figure.with(kind: "subfigure", supplement: [Figure], numbering: "(a)")
"#;

/// The Typst source with the house sub-figure definitions after its preamble (the set, show, let
/// and import rules at the top), or `None` when it defines `subfigure` already or imports a
/// project file that may.
pub fn add_typst_subfigure(source: &str) -> Option<String> {
    if OWN_SUBFIGURE.is_match(source) || IMPORTED_SUBFIGURE.is_match(source) {
        return None;
    }
    let mut at = 0;
    let mut in_rule = false;
    let mut start = 0;
    while start < source.len() {
        let end = source[start..]
            .find('\n')
            .map_or(source.len(), |i| start + i);
        let line = &source[start..end];
        if TYPST_RULE.is_match(line) {
            in_rule = true;
        } else if line.trim().is_empty() || line.starts_with("//") {
            in_rule = false;
        } else if !(in_rule && line.starts_with([' ', '\t', ')', '}', ']'])) {
            break;
        }
        if in_rule {
            at = (end + 1).min(source.len());
        }
        start = end + 1;
    }
    let (head, rest) = source.split_at(at);
    let blank_after =
        rest.trim().is_empty() || rest.trim_start_matches([' ', '\t']).starts_with('\n');
    let mut insert = String::new();
    if at > 0 && !head.ends_with('\n') {
        insert.push('\n');
    }
    if at > 0 {
        insert.push('\n');
    }
    insert.push_str(TYPST_SUBFIGURE);
    if !blank_after {
        insert.push('\n');
    }
    Some(format!("{head}{insert}{rest}"))
}
