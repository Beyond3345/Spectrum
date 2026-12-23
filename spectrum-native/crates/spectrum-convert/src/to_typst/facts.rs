//! What the LaTeX preamble says about the document: 2.8's `latexFacts` and `macroDefinitions`.

use super::command_uses;
use super::re::{self, all, exec, g, opt, re, span, test};
use crate::js::trim;
use crate::latex_read::{
    KeyValues, brace_arg, command_args, key_values, length_mm, optional_arg, typst_length,
    without_comments,
};

/// A theorem-like environment the document declares with `\newtheorem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TheoremStyle {
    pub display: String,
    /// plain, definition or remark.
    pub style: String,
    /// `\newtheorem*`: no number.
    pub starred: bool,
}

/// A theorem-like environment's function in Typst: its name, but for characters a Typst name
/// can't have, `theorem*` or `thm:main`.
pub(crate) fn theorem_function(name: &str) -> String {
    let named = name
        .replace('*', "-star")
        .replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "-");
    if named.starts_with(char::is_alphabetic) {
        named
    } else {
        format!("env-{named}")
    }
}

/// A colour the document defines with `\definecolor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Colour {
    pub model: String,
    pub spec: String,
}

/// The preamble's facts: the class and options, page, language, title, numbering, theorems,
/// bibliography, macros and what a picture needs to compile on its own.
#[allow(clippy::struct_excessive_bools, reason = "2.8's facts, one to a field")]
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Facts {
    pub klass: String,
    pub options: Vec<String>,
    pub size: f64,
    pub paper: &'static str,
    pub margin: Option<String>,
    pub text_width_mm: f64,
    /// (language, region); None for a babel language Typst isn't told.
    pub language: Option<(&'static str, &'static str)>,
    pub title: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
    pub pdf_title: Option<String>,
    pub pdf_author: Option<String>,
    /// What `\numberwithin` counts by section, in the order named.
    pub number_within: Vec<String>,
    /// By name, in the order declared.
    pub theorems: Vec<(String, TheoremStyle)>,
    pub solution: bool,
    pub page_numbers: bool,
    pub section_numbers: bool,
    pub bib_files: Vec<String>,
    pub bib_style: Option<String>,
    pub graphics_paths: Vec<String>,
    pub macros: String,
    pub colours: Vec<(String, Colour)>,
    pub picture_preamble: String,
    pub lst_language: Option<String>,
    pub beamer: bool,
}

impl Facts {
    /// A report or a book: a class with chapters.
    pub(crate) fn report(&self) -> bool {
        self.klass == "report" || self.klass == "book"
    }

    pub(crate) fn theorem_names(&self) -> Vec<String> {
        self.theorems.iter().map(|(name, _)| name.clone()).collect()
    }
}

const LANGUAGES: [(&str, &str, &str); 24] = [
    ("australian", "en", "AU"),
    ("british", "en", "GB"),
    ("UKenglish", "en", "GB"),
    ("english", "en", ""),
    ("american", "en", "US"),
    ("USenglish", "en", "US"),
    ("canadian", "en", "CA"),
    ("newzealand", "en", "NZ"),
    ("french", "fr", ""),
    ("german", "de", ""),
    ("ngerman", "de", ""),
    ("spanish", "es", ""),
    ("italian", "it", ""),
    ("portuguese", "pt", ""),
    ("dutch", "nl", ""),
    ("swedish", "sv", ""),
    ("danish", "da", ""),
    ("norsk", "nb", ""),
    ("finnish", "fi", ""),
    ("polish", "pl", ""),
    ("russian", "ru", ""),
    ("greek", "el", ""),
    ("chinese", "zh", ""),
    ("japanese", "ja", ""),
];
/// What a picture needs from the document's preamble when it is compiled on its own.
const DRAWING: [&str; 18] = [
    "tikz",
    "pgfplots",
    "pgfplotstable",
    "circuitikz",
    "tikz-cd",
    "siunitx",
    "amsmath",
    "amssymb",
    "amsfonts",
    "mathtools",
    "xcolor",
    "bm",
    "graphicx",
    "pgf",
    "tikz-3dplot",
    "chemfig",
    "mhchem",
    "babel",
];
const DRAWING_SETTINGS: [(&str, &str); 8] = [
    ("usetikzlibrary", "om"),
    ("usepgfplotslibrary", "om"),
    ("pgfplotsset", "om"),
    ("tikzset", "om"),
    ("ctikzset", "om"),
    ("sisetup", "om"),
    ("definecolor", "mmm"),
    ("colorlet", "mm"),
];

/// One use of a command: its arguments and where it is.
struct Use {
    args: Vec<Option<String>>,
    start: usize,
    end: usize,
}

impl Use {
    fn arg(&self, n: usize) -> &str {
        self.args.get(n).and_then(Option::as_deref).unwrap_or("")
    }
}

/// Each use of `\name` in text with the arguments of spec.
fn commands(text: &str, name: &str, spec: &str) -> Vec<Use> {
    command_uses(text, name, true)
        .into_iter()
        .filter_map(|(start, end)| {
            let parsed = command_args(text, end, spec)?;
            Some(Use {
                args: parsed.args,
                start,
                end: parsed.end,
            })
        })
        .collect()
}

struct Package {
    name: String,
    options: String,
    single: bool,
    source: String,
}

fn packages(text: &str) -> Vec<Package> {
    commands(text, "usepackage", "om")
        .iter()
        .flat_map(|used| {
            let list = used.arg(1);
            list.split(',')
                .map(|name| Package {
                    name: trim(name).to_owned(),
                    options: used.arg(0).to_owned(),
                    single: !list.contains(','),
                    source: text[used.start..used.end].to_owned(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The `\newtheorem` environments, each with the `\theoremstyle` before it.
fn theorems(text: &str) -> Vec<(String, TheoremStyle)> {
    let mut found: Vec<(String, TheoremStyle)> = Vec::new();
    let mut style = "plain".to_owned();
    for m in all(
        re!(r"\\theoremstyle\s*\{(\w+)\}|\\newtheorem(\*?)(?![A-Za-z])"),
        text,
    ) {
        if let Some(named) = opt(&m, 1) {
            named.clone_into(&mut style);
            continue;
        }
        let Some(parsed) = command_args(text, span(&m).1, "mom") else {
            continue;
        };
        let theorem = TheoremStyle {
            display: parsed.get(2).to_owned(),
            style: if matches!(style.as_str(), "plain" | "definition" | "remark") {
                style.clone()
            } else {
                "plain".to_owned()
            },
            starred: opt(&m, 2).is_some_and(|star| !star.is_empty()),
        };
        let name = trim(parsed.get(0)).to_owned();
        match found.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = theorem,
            None => found.push((name, theorem)),
        }
    }
    found
}

/// The page's margin as Typst writes it: one length, or the sides that have one.
fn margin(geometry: &KeyValues) -> Option<String> {
    let sides: Vec<(&str, Option<String>)> = ["left", "right", "top", "bottom"]
        .into_iter()
        .map(|side| {
            let pair = if side == "left" || side == "right" {
                "hmargin"
            } else {
                "vmargin"
            };
            let length = geometry
                .get(side)
                .or_else(|| geometry.get(pair))
                .or_else(|| geometry.get("margin"))
                .and_then(typst_length);
            (side, length)
        })
        .collect();
    let first = sides[0].1.clone();
    if first.is_some() && sides.iter().all(|(_, v)| *v == first) {
        return first;
    }
    let set: Vec<String> = sides
        .iter()
        .filter_map(|(side, v)| v.as_ref().map(|v| format!("{side}: {v}")))
        .collect();
    (!set.is_empty()).then(|| format!("({})", set.join(", ")))
}

/// What the LaTeX preamble says about the document, comments already gone or not.
#[allow(
    clippy::too_many_lines,
    reason = "2.8's facts, one to a field, in its order"
)]
pub(crate) fn latex_facts(preamble: &str) -> Facts {
    let text = without_comments(preamble);
    let text = text.as_str();
    let cls = exec(
        re!(r"\\documentclass\s*(?:\[([^\]]*)\])?\s*\{([^}]+)\}"),
        text,
    );
    let klass = cls.as_ref().map(|c| trim(g(c, 2)).to_owned());
    let options: Vec<String> = cls
        .as_ref()
        .map_or("", |c| g(c, 1))
        .split(',')
        .map(trim)
        .filter(|o| !o.is_empty())
        .map(str::to_owned)
        .collect();
    let packages = packages(text);
    let used = |name: &str| packages.iter().find(|p| p.name == name);
    let geometry_options: Vec<String> = used("geometry")
        .map(|p| p.options.clone())
        .into_iter()
        .chain(
            commands(text, "geometry", "m")
                .iter()
                .map(|c| c.arg(0).to_owned()),
        )
        .filter(|o| !o.is_empty())
        .collect();
    let geometry = key_values(&geometry_options.join(","));
    let babel = used("babel")
        .and_then(|p| {
            p.options
                .split(',')
                .map(trim)
                .rfind(|o| !o.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let hyper_options: Vec<String> = commands(text, "hypersetup", "m")
        .iter()
        .map(|c| c.arg(0).to_owned())
        .collect();
    let hyper = key_values(&hyper_options.join(","));
    let biblatex = key_values(used("biblatex").map_or("", |p| p.options.as_str()));
    let has = |option: &str| options.iter().any(|o| o == option) || geometry.has(option);
    let paper = if has("letterpaper") {
        "us-letter"
    } else if has("a5paper") {
        "a5"
    } else {
        "a4"
    };
    let margin_mm = geometry
        .get("margin")
        .or_else(|| geometry.get("hmargin"))
        .or_else(|| geometry.get("left"))
        .and_then(length_mm)
        .unwrap_or(25.0);
    let paper_mm = match paper {
        "us-letter" => 215.9,
        "a5" => 148.0,
        _ => 210.0,
    };
    let last = |name: &str, spec: &str, n: usize| {
        commands(text, name, spec)
            .last()
            .and_then(|c| c.args.get(n).cloned().flatten())
    };
    let mut number_within: Vec<String> = Vec::new();
    for m in all(
        re!(r"\\numberwithin\s*\{(\w+)\}\s*\{(?:section|chapter)\}"),
        text,
    ) {
        if !number_within.iter().any(|w| w == g(&m, 1)) {
            number_within.push(g(&m, 1).to_owned());
        }
    }
    Facts {
        beamer: klass.as_deref().is_some_and(|k| k.starts_with("beamer")),
        klass: klass.unwrap_or_else(|| "article".to_owned()),
        options: options.clone(),
        size: options
            .iter()
            .find_map(|o| exec(re!(r"^(\d+)pt$"), o).map(|m| re::number(g(&m, 1))))
            .unwrap_or(10.0),
        paper,
        margin: margin(&geometry),
        text_width_mm: paper_mm - 2.0 * margin_mm,
        language: match LANGUAGES.iter().find(|(name, ..)| *name == babel) {
            Some((_, language, region)) => Some((language, region)),
            None => babel.is_empty().then_some(("en", "")),
        },
        title: last("title", "om", 1),
        author: last("author", "om", 1),
        date: last("date", "m", 0),
        pdf_title: hyper.get("pdftitle").map(str::to_owned),
        pdf_author: hyper.get("pdfauthor").map(str::to_owned),
        number_within,
        theorems: theorems(text),
        solution: test(re!(r"\\newenvironment\s*\{solution\}"), text),
        page_numbers: !test(re!(r"\\pagestyle\s*\{empty\}"), text),
        section_numbers: !test(re!(r"\\setcounter\s*\{secnumdepth\}\s*\{0\}"), text)
            && !test(
                re!(
                    r"\\titleformat\*?\s*\{\\section\}(?:\[[^\]]*\])?\s*\{(?:[^{}]|\{[^{}]*\})*\}\s*\{\}"
                ),
                text,
            ),
        bib_files: commands(text, "addbibresource", "om")
            .iter()
            .map(|c| c.arg(1).to_owned())
            .chain(
                commands(text, "bibliography", "m")
                    .iter()
                    .flat_map(|c| c.arg(0).split(',').map(str::to_owned).collect::<Vec<_>>()),
            )
            .map(|f| trim(&f).to_owned())
            .filter(|f| !f.is_empty())
            .collect(),
        bib_style: biblatex
            .get("style")
            .or_else(|| biblatex.get("citestyle"))
            .map(str::to_owned),
        graphics_paths: commands(text, "graphicspath", "m")
            .iter()
            .flat_map(|c| {
                all(re!(r"\{([^{}]*)\}"), c.arg(0))
                    .iter()
                    .map(|m| g(m, 1).to_owned())
                    .collect::<Vec<_>>()
            })
            .collect(),
        macros: macro_definitions(text),
        colours: commands(text, "definecolor", "mmm")
            .iter()
            .map(|c| {
                let colour = Colour {
                    model: trim(c.arg(1)).to_owned(),
                    spec: c.arg(2).to_owned(),
                };
                (trim(c.arg(0)).to_owned(), colour)
            })
            .collect(),
        picture_preamble: picture_lines(text, &packages).join("\n"),
        lst_language: all(
            re!(r"\\lst(?:set|definestyle\s*\{[^}]*\})\s*\{([\s\S]*?)\n\}"),
            text,
        )
        .iter()
        .filter_map(|m| {
            let options = re::replace(re!(r"%[^\n]*"), g(m, 1), |_| String::new());
            key_values(&options).get("language").map(str::to_owned)
        })
        .find(|language| !language.is_empty()),
    }
}

/// The preamble lines a picture compiled on its own needs: its packages and their settings.
fn picture_lines(text: &str, packages: &[Package]) -> Vec<String> {
    let mut lines: Vec<String> = packages
        .iter()
        .filter(|p| DRAWING.contains(&p.name.as_str()))
        .map(|p| {
            if p.single {
                p.source.clone()
            } else if p.options.is_empty() {
                format!("\\usepackage{{{}}}", p.name)
            } else {
                format!("\\usepackage[{}]{{{}}}", p.options, p.name)
            }
        })
        .collect();
    for (name, spec) in DRAWING_SETTINGS {
        lines.extend(
            commands(text, name, spec)
                .iter()
                .map(|c| text[c.start..c.end].to_owned()),
        );
    }
    lines
}

/// Where a `\def\name…{body}` or a `\newcommand{\name}[n]{body}` ends, with its name; None when
/// it isn't one.
fn definition_end(text: &str, kind: &str, from: usize) -> Option<(String, usize)> {
    let mut end = from;
    if kind == "def" {
        let def = exec(re!(r"^\s*(\\[A-Za-z@]+)([^{]*)"), &text[end..])?;
        end += span(&def).1;
        return Some((g(&def, 1).to_owned(), brace_arg(text, end)?.end));
    }
    let name = if let Some(head) = brace_arg(text, end) {
        end = head.end;
        head.arg
    } else {
        let bare = exec(re!(r"^\s*(\\[A-Za-z@]+)"), &text[end..])?;
        end += span(&bare).1;
        g(&bare, 1).to_owned()
    };
    while let Some(more) = optional_arg(text, end) {
        end = more.end;
    }
    let bodies = if kind.ends_with("environment") { 2 } else { 1 };
    let mut ok = true;
    for _ in 0..bodies {
        match brace_arg(text, end) {
            Some(body) => end = body.end,
            None => ok = false,
        }
    }
    ok.then(|| (trim(&name).to_owned(), end))
}

/// The document's own macro definitions, for pandoc to expand: `\newcommand` and the like,
/// `\DeclareMathOperator` and `\def`.
fn macro_definitions(text: &str) -> String {
    let mut found = Vec::new();
    for m in all(
        re!(
            r"\\(newcommand|renewcommand|providecommand|DeclareRobustCommand|DeclareMathOperator|newenvironment|renewenvironment|def)(\*?)(?![A-Za-z])"
        ),
        text,
    ) {
        let (start, after) = span(&m);
        let Some((name, end)) = definition_end(text, g(&m, 1), after) else {
            continue;
        };
        // LaTeX's internals and the environments the converter writes itself are left to it
        let bare = name.strip_prefix('\\').unwrap_or(&name);
        if name.contains('@') || matches!(bare, "solution" | "familydefault" | "\\familydefault") {
            continue;
        }
        found.push(&text[start..end]);
    }
    found.join("\n")
}
