//! The LaTeX side: commands found outside comments, and the bibliography setup rewritten for biblatex (Biber) or
//! natbib with BibTeX.

use std::fmt::Write as _;
use std::ops::Range;

use super::{BibSetup, CitationStandard, Switched, apply};
use crate::error::RefError;

/// Packages that set how citations and the bibliography work; only one way may stay.
const CITATION_PACKAGES: &[&str] = &[
    "biblatex",
    "biblatex-chicago",
    "natbib",
    "cite",
    "apacite",
    "harvard",
    "chicago",
];

/// Language mappings older biblatex styles asked for (`\DeclareLanguageMapping{english}{english-apa}`).
const MAPPED_STYLES: &[&str] = &[
    "apa",
    "mla",
    "chicago",
    "ieee",
    "nature",
    "vancouver",
    "lncs",
    "acs",
    "harvard",
];

/// natbib's citation-shape options, replaced as a set.
const NATBIB_SHAPES: &[&str] = &[
    "numbers",
    "authoryear",
    "round",
    "square",
    "curly",
    "angle",
    "super",
    "sort",
    "compress",
    "sort&compress",
];

/// natbib's other options, which go with it when it leaves a line it shares.
const NATBIB_OTHERS: &[&str] = &[
    "colon",
    "semicolon",
    "comma",
    "openbib",
    "sectionbib",
    "longnamesfirst",
    "nonamebreak",
    "merge",
    "elide",
    "mcite",
];

/// biblatex's usual options, the same way.
const BIBLATEX_KEYS: &[&str] = &[
    "backend",
    "style",
    "citestyle",
    "bibstyle",
    "natbib",
    "sorting",
    "sortcites",
    "maxnames",
    "minnames",
    "maxbibnames",
    "minbibnames",
    "maxcitenames",
    "mincitenames",
    "giveninits",
    "uniquename",
    "uniquelist",
    "autocite",
    "autolang",
    "backref",
    "block",
    "date",
    "urldate",
    "dashed",
    "doi",
    "eprint",
    "isbn",
    "url",
    "refsection",
    "refsegment",
    "defernumbers",
    "bibencoding",
];

/// The classes in TeX Live that load natbib themselves: loading it again with options stops LaTeX, and biblatex
/// can't be loaded beside it.
const NATBIB_CLASSES: &[&str] = &[
    "aastex62",
    "aastex63",
    "aastex631",
    "aastex7",
    "aastex701",
    "achemso",
    "acmart",
    "asmeconf",
    "asmejour",
    "beilstein",
    "cascadilla",
    "cjs-rcs-article",
    "elsarticle",
    "iagproc",
    "jmlr",
    "oup-authoring-template",
    "revtex4",
    "revtex4-1",
    "revtex4-2",
    "wsemclassic",
];

/// Those of them that write their own `\bibliographystyle`: BibTeX refuses a second.
const STYLED_CLASSES: &[&str] = &["beilstein", "jmlr"];

/// natbib's own citation commands, which biblatex knows only with `natbib=true`.
const NATBIB_COMMANDS: &[&str] = &[
    "citet",
    "Citet",
    "citep",
    "Citep",
    "citealt",
    "Citealt",
    "citealp",
    "Citealp",
    "citeyearpar",
    "citetext",
    "defcitealias",
    "citetalias",
    "citepalias",
];

/// biblatex's citation commands with their natbib equals (plain, and with `*`, which leaves the author out).
const BIBLATEX_COMMANDS: &[(&str, &str, &str)] = &[
    ("parencite", "citep", "citeyearpar"),
    ("Parencite", "Citep", "citeyearpar"),
    ("autocite", "citep", "citeyearpar"),
    ("Autocite", "Citep", "citeyearpar"),
    ("smartcite", "citep", "citeyearpar"),
    ("Smartcite", "Citep", "citeyearpar"),
    ("textcite", "citet", "citet"),
    ("Textcite", "Citet", "Citet"),
];

/// biblatex's citation commands natbib has nothing like.
const BIBLATEX_ONLY: &[&str] = &[
    "parencites",
    "Parencites",
    "textcites",
    "Textcites",
    "autocites",
    "Autocites",
    "smartcites",
    "cites",
    "Cites",
    "footcite",
    "footcites",
    "footcitetext",
    "supercite",
    "supercites",
    "fullcite",
    "footfullcite",
    "citetitle",
    "citedate",
    "citeurl",
    "volcite",
    "pvolcite",
];

/// The text with comments blanked, byte for byte, so offsets still match.
fn mask(text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'%' => {
                while i < b.len() && b[i] != b'\n' {
                    out[i] = b' ';
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// One command: its whole extent, its `[…]` contents and each `{…}`'s contents.
#[derive(Debug, Clone)]
struct Cmd {
    range: Range<usize>,
    opts: Option<Range<usize>>,
    args: Vec<Range<usize>>,
}

/// The index just past the group opened at `at` (`open` there), nested groups and escapes skipped.
fn close_of(m: &[u8], at: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = at;
    while i < m.len() {
        match m[i] {
            b'\\' => i += 1,
            c if c == open => depth += 1,
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn skip_space(m: &[u8], mut i: usize) -> usize {
    while i < m.len() && matches!(m[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    i
}

/// Every `\name[opt]{arg}…` with `nargs` arguments outside comments.
#[allow(clippy::many_single_char_names)]
fn find(m: &[u8], name: &str, nargs: usize) -> Vec<Cmd> {
    let needle = format!("\\{name}");
    let n = needle.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + n.len() <= m.len() {
        if &m[i..i + n.len()] != n
            || m.get(i + n.len())
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'@')
            || (i > 0 && m[i - 1] == b'\\')
        {
            i += 1;
            continue;
        }
        let start = i;
        // just past what the command has taken so far; spaces count only before a bracket
        let mut j = i + n.len();
        let mut opts = None;
        let k = skip_space(m, j);
        if m.get(k) == Some(&b'[')
            && let Some(end) = close_of(m, k, b'[', b']')
        {
            opts = Some(k + 1..end - 1);
            j = end;
        }
        let mut args = Vec::new();
        for _ in 0..nargs {
            let k = skip_space(m, j);
            match (m.get(k), close_of(m, k, b'{', b'}')) {
                (Some(b'{'), Some(end)) => {
                    args.push(k + 1..end - 1);
                    j = end;
                }
                _ => break,
            }
        }
        if args.len() == nargs {
            out.push(Cmd {
                range: start..j,
                opts,
                args,
            });
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// The command's whole line(s) and newline when nothing else is on them, else just the command.
fn removal(text: &str, m: &[u8], range: &Range<usize>) -> Range<usize> {
    let start = text[..range.start].rfind('\n').map_or(0, |p| p + 1);
    let end = text[range.end..]
        .find('\n')
        .map_or(text.len(), |p| range.end + p + 1);
    let blank = |r: Range<usize>| m[r].iter().all(u8::is_ascii_whitespace);
    if blank(start..range.start) && blank(range.end..end) {
        start..end
    } else {
        range.clone()
    }
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |p| at + p + 1)
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |p| p + 1)
}

/// Comma-separated pieces outside braces, trimmed, empty ones dropped.
fn split_list(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut cur) = (0i32, String::new());
    for c in s.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out.into_iter()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

fn key_of(option: &str) -> &str {
    option.split('=').next().unwrap_or("").trim()
}

fn value_of(option: &str) -> &str {
    option.split_once('=').map_or("", |(_, v)| v.trim())
}

/// A package line: which packages it loads.
struct Package {
    cmd: Cmd,
    names: Vec<String>,
}

/// What the document holds now.
struct Found {
    packages: Vec<Package>,
    styles: Vec<Cmd>,
    bibliographies: Vec<Cmd>,
    resources: Vec<Cmd>,
    prints: Vec<Cmd>,
    mappings: Vec<Cmd>,
    options: Vec<Cmd>,
    begin: Option<usize>,
    end: Option<usize>,
}

impl Found {
    fn read(text: &str, m: &[u8]) -> Self {
        let packages = ["usepackage", "RequirePackage"]
            .iter()
            .flat_map(|n| find(m, n, 1))
            .map(|cmd| Package {
                names: split_list(&text[cmd.args[0].clone()]),
                cmd,
            })
            .collect();
        let at = |needle: &str| {
            let n = needle.as_bytes();
            m.windows(n.len()).position(|w| w == n)
        };
        Self {
            packages,
            styles: find(m, "bibliographystyle", 1),
            bibliographies: find(m, "bibliography", 1),
            resources: find(m, "addbibresource", 1),
            prints: find(m, "printbibliography", 0),
            mappings: find(m, "DeclareLanguageMapping", 2),
            options: find(m, "ExecuteBibliographyOptions", 1),
            begin: at("\\begin{document}"),
            end: at("\\end{document}"),
        }
    }

    fn package(&self, name: &str) -> Option<&Package> {
        self.packages
            .iter()
            .find(|p| p.names.iter().any(|n| n == name))
    }

    fn in_body(&self, cmd: &Cmd) -> bool {
        self.begin.is_some_and(|b| cmd.range.start > b)
    }

    /// The `.bib` files named, with their extension, in order and once each.
    fn bib_files(&self, text: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let named = self
            .resources
            .iter()
            .map(|c| text[c.args[0].clone()].trim().to_owned())
            .chain(
                self.bibliographies
                    .iter()
                    .flat_map(|c| split_list(&text[c.args[0].clone()])),
            );
        for name in named {
            let name = if name.to_ascii_lowercase().ends_with(".bib") {
                name
            } else {
                format!("{name}.bib")
            };
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }
}

/// The class a document or class loads, with its options.
fn class_of(text: &str, m: &[u8]) -> Option<(String, String)> {
    ["documentclass", "LoadClass"].iter().find_map(|n| {
        let c = find(m, n, 1).into_iter().next()?;
        Some((
            text[c.args[0].clone()].trim().to_owned(),
            c.opts.map_or(String::new(), |o| text[o].to_owned()),
        ))
    })
}

/// The class and style files a text loads, whether or not the project has them.
pub(super) fn loads(text: &str) -> Vec<String> {
    let m = mask(text);
    let packages = Found::read(text, &m).packages;
    let styles = packages.into_iter().flat_map(|p| p.names);
    let class = class_of(text, &m).map(|c| format!("{}.cls", c.0));
    class
        .into_iter()
        .chain(styles.map(|n| format!("{n}.sty")))
        .collect()
}

/// What loads natbib besides the document's own packages.
enum NatbibFrom {
    /// A class known to.
    Class(String),
    /// A class or style of the project's own, which may do so only with some option.
    File(String),
}

/// What outside the document's own text loads natbib. An error where a file it reads sets the bibliography up.
fn natbib_from(
    text: &str,
    m: &[u8],
    outside: &[(String, String)],
) -> Result<Option<NatbibFrom>, RefError> {
    let loads_it = |class: &str, options: &str| {
        NATBIB_CLASSES.contains(&class)
            && !split_list(options)
                .iter()
                .any(|o| o == "nonatbib" || o.replace(' ', "") == "natbib=false")
    };
    let own = class_of(text, m);
    let options = own.as_ref().map_or("", |c| c.1.as_str());
    let mut from = own
        .as_ref()
        .filter(|c| loads_it(&c.0, options))
        .map(|c| NatbibFrom::Class(c.0.clone()));
    for (name, part) in outside {
        let masked = mask(part);
        let found = Found::read(part, &masked);
        let style_file = [".cls", ".sty"].iter().any(|e| name.ends_with(e));
        let class = class_of(part, &masked);
        // a chapter that is a document of its own sets itself up
        if !style_file && class.is_some() {
            continue;
        }
        let elsewhere = if style_file {
            CITATION_PACKAGES
                .iter()
                .any(|p| *p != "natbib" && found.package(p).is_some())
        } else {
            CITATION_PACKAGES.iter().any(|p| found.package(p).is_some())
                || !(found.styles.is_empty()
                    && found.bibliographies.is_empty()
                    && found.resources.is_empty()
                    && found.prints.is_empty())
        };
        if elsewhere {
            return Err(RefError::Invalid(format!(
                "The bibliography is set up in {name}, which the main document reads. Change it there."
            )));
        }
        if from.is_none()
            && (found.package("natbib").is_some() || class.is_some_and(|c| loads_it(&c.0, &c.1)))
        {
            from = Some(NatbibFrom::File(name.clone()));
        }
    }
    Ok(from)
}

pub(super) fn detect(text: &str) -> BibSetup {
    let m = mask(text);
    let f = Found::read(text, &m);
    let bib_files = f.bib_files(text);
    if f.package("biblatex-chicago").is_some() {
        return BibSetup {
            standard: Some(CitationStandard::Chicago),
            style: "chicago-authordate".into(),
            biblatex: Some(true),
            bib_files,
        };
    }
    if let Some(p) = f.package("biblatex") {
        let opts = p
            .cmd
            .opts
            .clone()
            .map(|r| split_list(&text[r]))
            .unwrap_or_default();
        let style = opts
            .iter()
            .find(|o| key_of(o) == "style")
            .or_else(|| opts.iter().find(|o| key_of(o) == "bibstyle"))
            .map_or("numeric", |o| value_of(o))
            .to_owned();
        return BibSetup {
            standard: CitationStandard::from_biblatex(&style),
            style,
            biblatex: Some(true),
            bib_files,
        };
    }
    let style = f
        .styles
        .first()
        .map(|c| text[c.args[0].clone()].trim().to_owned())
        .unwrap_or_default();
    let bibtex = !style.is_empty() || !f.bibliographies.is_empty() || f.package("natbib").is_some();
    BibSetup {
        standard: CitationStandard::from_bibtex(&style),
        style,
        biblatex: bibtex.then_some(false),
        bib_files,
    }
}

/// Whether the document reads other files, whose citation commands aren't seen here.
fn has_parts(m: &[u8]) -> bool {
    ["input", "include", "subfile"]
        .iter()
        .any(|n| !find(m, n, 1).is_empty())
}

/// The edits being gathered, and what they took out.
struct Plan<'a> {
    text: &'a str,
    m: &'a [u8],
    edits: Vec<(Range<usize>, String)>,
    removed: Vec<String>,
    /// What is left for the user to do.
    by_hand: Vec<String>,
    /// The first citation package's line taken out: where a new package goes.
    spot: Option<usize>,
}

impl Plan<'_> {
    fn note(&mut self, what: &str) {
        if !self.removed.iter().any(|r| r == what) {
            self.removed.push(what.to_owned());
        }
    }

    fn remove(&mut self, cmd: &Cmd, what: &str) -> usize {
        let range = removal(self.text, self.m, &cmd.range);
        self.edits.push((range, String::new()));
        self.note(what);
        self.edits.len() - 1
    }

    /// Takes the citation packages in `drop` out of the document: a line of their own goes, a mixed list keeps
    /// its other packages.
    fn drop_packages(&mut self, found: &Found, drop: &[&str]) {
        for p in &found.packages {
            let (gone, kept): (Vec<&String>, Vec<&String>) =
                p.names.iter().partition(|n| drop.contains(&n.as_str()));
            if gone.is_empty() {
                continue;
            }
            for g in &gone {
                self.note(g);
            }
            if kept.is_empty() {
                let range = removal(self.text, self.m, &p.cmd.range);
                self.spot.get_or_insert(range.start);
                self.edits.push((range, String::new()));
            } else {
                let list = kept
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(",");
                self.edits.push((p.cmd.args[0].clone(), list));
                // the options go to every package on the line
                if let Some(range) = &p.cmd.opts {
                    let natbib = gone.iter().any(|g| *g == "natbib");
                    let biblatex = gone.iter().any(|g| g.starts_with("biblatex"));
                    let all = split_list(&self.text[range.clone()]);
                    let left: Vec<&str> = all
                        .iter()
                        .map(String::as_str)
                        .filter(|o| {
                            !(natbib && (NATBIB_SHAPES.contains(o) || NATBIB_OTHERS.contains(o))
                                || biblatex && BIBLATEX_KEYS.contains(&key_of(o)))
                        })
                        .collect();
                    if left.is_empty() {
                        self.edits
                            .push((range.start - 1..range.end + 1, String::new()));
                    } else if left.len() < all.len() {
                        self.edits.push((range.clone(), left.join(",")));
                    }
                }
            }
        }
    }

    fn drop_stale(&mut self, found: &Found, options_too: bool) {
        for c in &found.mappings {
            let target = self.text[c.args[1].clone()].trim().to_ascii_lowercase();
            if MAPPED_STYLES
                .iter()
                .any(|s| target.ends_with(&format!("-{s}")))
            {
                self.remove(c, "\\DeclareLanguageMapping");
            }
        }
        if options_too {
            for c in &found.options {
                self.remove(c, "\\ExecuteBibliographyOptions");
            }
        }
    }

    /// biblatex's citation commands as natbib's; the ones it has nothing like are named for the user.
    fn natbib_commands(&mut self) {
        // a use, not \newcommand{\parencite}: a star, options or a key follow
        let used = |name: &str| -> Vec<(Range<usize>, bool)> {
            find(self.m, name, 0)
                .iter()
                .filter_map(|c| {
                    let end = c.range.start + 1 + name.len();
                    let star = self.m.get(end) == Some(&b'*');
                    let next = skip_space(self.m, end + usize::from(star));
                    matches!(self.m.get(next), Some(b'[' | b'{' | b'('))
                        .then(|| (c.range.start..end + usize::from(star), star))
                })
                .collect()
        };
        let mut edits = Vec::new();
        for (name, plain, starred) in BIBLATEX_COMMANDS {
            for (range, star) in used(name) {
                edits.push((range, format!("\\{}", if star { starred } else { plain })));
            }
        }
        let left: Vec<String> = BIBLATEX_ONLY
            .iter()
            .filter(|n| !used(n).is_empty())
            .map(|n| format!("\\{n}"))
            .collect();
        self.edits.extend(edits);
        if !left.is_empty() {
            self.by_hand.push(format!(
                "natbib has no {}: change {} by hand.",
                left.join(", "),
                if left.len() == 1 { "it" } else { "them" }
            ));
        }
    }

    /// Puts `line` (with its newline) where the removed citation package was, else after the preamble's last
    /// package, else before `\begin{document}`, else after `\documentclass`.
    fn place_package(&mut self, found: &Found, line: String) {
        if let Some(spot) = self.spot
            && let Some(e) = self
                .edits
                .iter_mut()
                .find(|(r, w)| r.start == spot && w.is_empty())
        {
            e.1 = line;
            return;
        }
        let before_body = |c: &Cmd| found.begin.is_none_or(|b| c.range.start < b);
        let at = found
            .packages
            .iter()
            .filter(|p| before_body(&p.cmd))
            .map(|p| line_end(self.text, p.cmd.range.end))
            .max()
            .or_else(|| found.begin.map(|b| line_start(self.text, b)))
            .or_else(|| {
                find(self.m, "documentclass", 1)
                    .first()
                    .map(|c| line_end(self.text, c.range.end))
            })
            .unwrap_or(0);
        let line = if at > 0 && !self.text[..at].ends_with('\n') {
            format!("\n{line}")
        } else {
            line
        };
        self.edits.push((at..at, line));
    }

    /// Before `\end{document}`'s line, else at the end.
    fn at_end(&mut self, found: &Found, block: String) {
        if let Some(e) = found.end {
            let at = line_start(self.text, e);
            self.edits.push((at..at, block));
        } else {
            let block = if self.text.ends_with('\n') || self.text.is_empty() {
                block
            } else {
                format!("\n{block}")
            };
            self.edits.push((self.text.len()..self.text.len(), block));
        }
    }
}

fn names_or(found: &[String], bibs: &[String]) -> Vec<String> {
    if !found.is_empty() {
        return found.to_vec();
    }
    let given: Vec<String> = bibs
        .iter()
        .map(|b| {
            if b.to_ascii_lowercase().ends_with(".bib") {
                b.clone()
            } else {
                format!("{b}.bib")
            }
        })
        .collect();
    if given.is_empty() {
        vec!["references.bib".into()]
    } else {
        given
    }
}

/// biblatex's options for `style`: its `style=` replaced, `citestyle=`/`bibstyle=` dropped, `backend=biber`; the
/// rest kept in order. `natbib` adds `natbib=true`.
fn biblatex_options(old: &str, style: &str, natbib: bool) -> String {
    let mut out = Vec::new();
    let (mut has_backend, mut has_style) = (false, false);
    for o in split_list(old) {
        match key_of(&o) {
            "style" if !has_style => {
                has_style = true;
                out.push(format!("style={style}"));
            }
            "style" | "citestyle" | "bibstyle" => {}
            "backend" => {
                has_backend = true;
                out.push("backend=biber".into());
            }
            _ => out.push(o),
        }
    }
    let mut front = Vec::new();
    if !has_backend {
        front.push("backend=biber".to_owned());
    }
    if !has_style {
        front.push(format!("style={style}"));
    }
    front.extend(out);
    if natbib && !front.iter().any(|o| key_of(o) == "natbib") {
        front.push("natbib=true".to_owned());
    }
    front.join(",")
}

fn natbib_options(old: &str, numeric: bool) -> String {
    let mut out: Vec<String> = if numeric {
        vec!["numbers".into(), "sort&compress".into()]
    } else {
        vec!["authoryear".into(), "round".into()]
    };
    out.extend(
        split_list(old)
            .into_iter()
            .filter(|o| !NATBIB_SHAPES.contains(&o.as_str())),
    );
    out.join(",")
}

/// `\setcitestyle`'s, where `numbers` doesn't bring its brackets.
fn citestyle_options(old: &str, numeric: bool) -> String {
    let options = natbib_options(old, numeric);
    match options.strip_prefix("numbers,") {
        Some(rest) => format!("numbers,square,{rest}"),
        None => options,
    }
}

pub(super) fn switch(
    text: &str,
    to: CitationStandard,
    biblatex: bool,
    bibs: &[String],
    outside: &[(String, String)],
) -> Result<Switched, RefError> {
    let m = mask(text);
    let natbib = natbib_from(text, &m, outside)?;
    let found = Found::read(text, &m);
    let files = names_or(&found.bib_files(text), bibs);
    let mut plan = Plan {
        text,
        m: &m,
        edits: Vec::new(),
        removed: Vec::new(),
        by_hand: Vec::new(),
        spot: None,
    };
    if biblatex {
        if let Some(NatbibFrom::Class(name) | NatbibFrom::File(name)) = &natbib {
            return Err(RefError::Invalid(format!(
                "{name} loads natbib, and BibLaTeX doesn’t work beside it. Choose BibTeX (natbib) instead."
            )));
        }
        to_biblatex(&mut plan, &found, to, &files);
    } else {
        if let Some(NatbibFrom::Class(name)) = &natbib
            && STYLED_CLASSES.contains(&name.as_str())
        {
            return Err(RefError::Invalid(format!(
                "{name} sets its own citation style, so it can’t be changed here."
            )));
        }
        to_bibtex(&mut plan, &found, to, &files, natbib.as_ref())?;
    }
    let way = if biblatex {
        format!("BibLaTeX (Biber), style={}", to.biblatex_style())
    } else {
        format!(
            "natbib and BibTeX, {}",
            to.bibtex_style().unwrap_or_default()
        )
    };
    let new = apply(text, plan.edits);
    let summary = if new == text {
        format!("Already {} with {way}.", to.label())
    } else if plan.removed.is_empty() {
        format!("Now {} with {way}.", to.label())
    } else {
        format!(
            "Now {} with {way}. Took out {}.",
            to.label(),
            plan.removed.join(", ")
        )
    };
    let summary = std::iter::once(summary)
        .chain(plan.by_hand)
        .collect::<Vec<_>>()
        .join(" ");
    Ok(Switched { text: new, summary })
}

fn to_biblatex(plan: &mut Plan<'_>, found: &Found, to: CitationStandard, files: &[String]) {
    let text = plan.text;
    let style = to.biblatex_style();
    let kept = found
        .packages
        .iter()
        .find(|p| p.names.len() == 1 && p.names[0] == "biblatex");
    let drop: Vec<&str> = CITATION_PACKAGES
        .iter()
        .copied()
        .filter(|n| kept.is_none() || *n != "biblatex")
        .collect();
    plan.drop_packages(found, &drop);
    // a biblatex-chicago line taken out is replaced by plain biblatex: not news
    plan.removed.retain(|r| r != "biblatex");
    for c in &found.styles {
        plan.remove(c, "\\bibliographystyle");
    }
    plan.drop_stale(found, false);
    // natbib's own set-up commands, which biblatex has no use for
    for (name, args) in [("setcitestyle", 1), ("bibpunct", 6)] {
        for c in &find(plan.m, name, args) {
            plan.remove(c, &format!("\\{name}"));
        }
    }
    let natbib = NATBIB_COMMANDS
        .iter()
        .any(|n| !find(plan.m, n, 0).is_empty())
        || (found.package("natbib").is_some() && has_parts(plan.m));
    let resources: String = if found.resources.is_empty() {
        files.iter().fold(String::new(), |mut s, f| {
            let _ = writeln!(s, "\\addbibresource{{{f}}}");
            s
        })
    } else {
        String::new()
    };
    if let Some(p) = kept {
        let old = p.cmd.opts.clone().map_or("", |r| &text[r]);
        let opts = biblatex_options(old, style, natbib);
        if opts != old {
            let name = text[p.cmd.range.start + 1..]
                .split(['[', '{', ' ', '\n'])
                .next()
                .unwrap_or("usepackage");
            plan.edits
                .push((p.cmd.range.clone(), format!("\\{name}[{opts}]{{biblatex}}")));
        }
        if !resources.is_empty() {
            let at = line_end(text, p.cmd.range.end);
            let block = if text[..at].ends_with('\n') {
                resources
            } else {
                format!("\n{resources}")
            };
            plan.edits.push((at..at, block));
        }
    } else {
        let line = format!(
            "\\usepackage[{}]{{biblatex}}\n{resources}",
            biblatex_options("", style, natbib)
        );
        plan.place_package(found, line);
    }
    let mut printed = !found.prints.is_empty();
    for c in &found.bibliographies {
        if found.in_body(c) && !printed {
            printed = true;
            plan.edits
                .push((c.range.clone(), "\\printbibliography".into()));
        } else {
            plan.remove(c, "\\bibliography");
        }
    }
    if !printed {
        plan.at_end(found, "\\printbibliography\n".into());
    }
}

fn to_bibtex(
    plan: &mut Plan<'_>,
    found: &Found,
    to: CitationStandard,
    files: &[String],
    natbib: Option<&NatbibFrom>,
) -> Result<(), RefError> {
    let text = plan.text;
    let style = to
        .bibtex_style()
        .ok_or_else(|| RefError::Invalid(format!("{} has no BibTeX style.", to.label())))?;
    let kept = found.packages.iter().find(|p| {
        p.names.len() == 1
                && p.names[0] == "natbib"
                // loaded again, it may have no options
                && (natbib.is_none() || p.cmd.opts.is_none())
    });
    let drop: Vec<&str> = CITATION_PACKAGES
        .iter()
        .copied()
        .filter(|n| kept.is_none() || *n != "natbib")
        .collect();
    plan.drop_packages(found, &drop);
    for c in &found.resources {
        plan.remove(c, "\\addbibresource");
    }
    plan.drop_stale(found, true);
    plan.natbib_commands();
    if found.package("biblatex").is_some() && has_parts(plan.m) {
        plan.by_hand.push(
            "In the files it includes, change \\parencite and \\autocite to \\citep, and \\textcite to \\citet."
                .into(),
        );
    }
    let opts_line = |old: &str| natbib_options(old, to.numeric());
    let styles = find(plan.m, "setcitestyle", 1);
    if let Some(from) = natbib {
        plan.removed.retain(|r| r != "natbib");
        if kept.is_none() && matches!(from, NatbibFrom::File(_)) {
            plan.place_package(found, "\\usepackage{natbib}\n".into());
        }
        if styles.is_empty() {
            let line = format!(
                "\\setcitestyle{{{}}}\n",
                citestyle_options("", to.numeric())
            );
            let at = found.begin.map_or(text.len(), |b| line_start(text, b));
            plan.edits.push((at..at, line));
        }
    }
    // these would overrule the package's options
    for (i, c) in styles.iter().enumerate() {
        if i == 0 {
            let options = citestyle_options(&text[c.args[0].clone()], to.numeric());
            plan.edits.push((c.args[0].clone(), options));
        } else {
            plan.remove(c, "\\setcitestyle");
        }
    }
    for c in &find(plan.m, "bibpunct", 6) {
        plan.remove(c, "\\bibpunct");
    }
    match kept {
        _ if natbib.is_some() => {}
        Some(p) => {
            let old = p.cmd.opts.clone().map_or("", |r| &text[r]);
            let opts = opts_line(old);
            if opts != old {
                plan.edits.push((
                    p.cmd.range.clone(),
                    format!("\\usepackage[{opts}]{{natbib}}"),
                ));
            }
        }
        None => plan.place_package(
            found,
            format!("\\usepackage[{}]{{natbib}}\n", opts_line("")),
        ),
    }
    let mut has_style = false;
    for (i, c) in found.styles.iter().enumerate() {
        if i == 0 {
            has_style = true;
            if text[c.args[0].clone()].trim() != style {
                plan.edits
                    .push((c.range.clone(), format!("\\bibliographystyle{{{style}}}")));
            }
        } else {
            plan.remove(c, "\\bibliographystyle");
        }
    }
    let names: Vec<&str> = files
        .iter()
        .map(|f| {
            f.strip_suffix(".bib")
                .or_else(|| f.strip_suffix(".BIB"))
                .unwrap_or(f)
        })
        .collect();
    let block = format!(
        "{}\\bibliography{{{}}}",
        if has_style {
            String::new()
        } else {
            format!("\\bibliographystyle{{{style}}}\n")
        },
        names.join(",")
    );
    for c in found.bibliographies.iter().filter(|c| !found.in_body(c)) {
        plan.remove(c, "\\bibliography");
    }
    let body = found.bibliographies.iter().find(|c| found.in_body(c));
    let mut placed = body.is_some();
    if let Some(c) = body
        && !has_style
    {
        // a \bibliography with no style: the style goes just before it
        let at = c.range.start;
        plan.edits
            .push((at..at, format!("\\bibliographystyle{{{style}}}\n")));
    }
    for c in &found.prints {
        if placed {
            plan.remove(c, "\\printbibliography");
        } else {
            placed = true;
            plan.edits.push((c.range.clone(), block.clone()));
        }
    }
    if !placed {
        plan.at_end(found, format!("{block}\n"));
    }
    Ok(())
}
