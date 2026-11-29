//! What a preamble loads, and the xjyutping lines the editor writes into it.

use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::fonts::font_line;
use super::options::{JyutpingEngine, JyutpingOptions, package_options};
use super::scan::{begin_line, code_of};
use super::{JyutpingError, js_trim, re};

/// The CJK support a document loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CjkKind {
    Ctex,
    XeCjk,
    LuatexjaFontspec,
    Luatexja,
}

impl CjkKind {
    /// The package's name: `ctex`, `xeCJK`, `luatexja-fontspec` or `luatexja`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ctex => "ctex",
            Self::XeCjk => "xeCJK",
            Self::LuatexjaFontspec => "luatexja-fontspec",
            Self::Luatexja => "luatexja",
        }
    }

    pub fn is_lua(self) -> bool {
        matches!(self, Self::Luatexja | Self::LuatexjaFontspec)
    }
}

const CJK_KINDS: [CjkKind; 4] = [
    CjkKind::Ctex,
    CjkKind::XeCjk,
    CjkKind::LuatexjaFontspec,
    CjkKind::Luatexja,
];

const OPTIONAL: &str = r"\[(?:[^\[\]{}]|\{(?:[^{}]|\{[^{}]*\})*\})*\]";
static PACKAGE: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"\\(?:usepackage|RequirePackage)\s*({OPTIONAL})?\s*\{{([^{{}}]*)\}}"
    ))
});
static CTEX_CLASS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\\documentclass\s*(?:\[[^\]]*\])?\s*\{\s*ctex(?:art|rep|book|beamer)\s*\}")
});
static FONT: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"\\(?:setCJKmainfont|setmainjfont)\s*(?:{OPTIONAL})?\s*\{{[^{{}}]*\}}(?:\s*{OPTIONAL})?"
    ))
});
static SETUP: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\xjyutpingsetup\s*\{(?:[^{}]|\{(?:[^{}]|\{[^{}]*\})*\})*\}"));

/// A Chinese character (CJK Unified Ideographs, Extension A, Compatibility Ideographs).
fn is_cjk_char(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}')
}

/// A package line's names: `a, b` → `["a", "b"]`.
fn names(m: &Captures) -> Vec<String> {
    m.get(2)
        .map_or("", |g| g.as_str())
        .split(',')
        .map(|n| js_trim(n).to_owned())
        .collect()
}

fn loads(m: &Captures, package: &str) -> bool {
    names(m).iter().any(|n| n == package)
}

/// The text holds a Chinese character outside its comments.
pub fn has_chinese(text: &str) -> bool {
    let lines: Vec<&str> = text.split('\n').collect();
    code_of(&lines)
        .iter()
        .any(|code| code.chars().any(is_cjk_char))
}

/// The preamble's code lines: up to and with `\begin{document}`, or every line when it has none.
fn preamble_codes(lines: &[&str]) -> Vec<String> {
    let upto = begin_line(lines).map_or(lines.len(), |b| b + 1);
    code_of(&lines[..upto])
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// The document loads xjyutping in its preamble (outside comments).
pub fn loads_xjyutping(text: &str) -> bool {
    let lines: Vec<&str> = text.split('\n').collect();
    preamble_codes(&lines)
        .iter()
        .any(|code| PACKAGE.captures_iter(code).any(|m| loads(&m, "xjyutping")))
}

/// A regex match in a line: its place, its text and (for a package line) its names.
#[derive(Debug, Clone)]
struct Hit {
    line: usize,
    start: usize,
    end: usize,
    text: String,
    names: Vec<String>,
}

fn hit(line: usize, m: &Captures) -> Hit {
    let whole = m
        .get(0)
        .map_or((0, 0, ""), |g| (g.start(), g.end(), g.as_str()));
    Hit {
        line,
        start: whole.0,
        end: whole.1,
        text: whole.2.to_owned(),
        names: names(m),
    }
}

/// The CJK support the preamble's code lines load first, with its line and (for a package) its match.
fn cjk_support<S: AsRef<str>>(codes: &[S]) -> Option<(CjkKind, usize, Option<Hit>)> {
    for (n, code) in codes.iter().enumerate() {
        let code = code.as_ref();
        if CTEX_CLASS.is_match(code) {
            return Some((CjkKind::Ctex, n, None));
        }
        for m in PACKAGE.captures_iter(code) {
            let list = names(&m);
            if let Some(kind) = CJK_KINDS
                .into_iter()
                .find(|k| list.iter().any(|n| n == k.name()))
            {
                return Some((kind, n, Some(hit(n, &m))));
            }
        }
    }
    None
}

/// The CJK support a document loads, or `None`.
pub fn cjk_kind(text: &str) -> Option<CjkKind> {
    let lines: Vec<&str> = text.split('\n').collect();
    cjk_support(&preamble_codes(&lines)).map(|(kind, _, _)| kind)
}

fn package_line(options: &JyutpingOptions) -> String {
    let opts = package_options(options);
    if opts.is_empty() {
        "\\usepackage{xjyutping}".to_owned()
    } else {
        format!("\\usepackage[{opts}]{{xjyutping}}")
    }
}

/// A package line's text with its list of names swapped for `list`.
fn with_names(text: &str, list: &str) -> String {
    let at = text.rfind('{').unwrap_or(text.len());
    format!("{}{{{list}}}", &text[..at])
}

/// The preamble being changed: its lines, each `None` once dropped.
struct Lines(Vec<Option<String>>);

impl Lines {
    fn live(&self) -> Vec<&str> {
        self.0.iter().flatten().map(String::as_str).collect()
    }

    fn compact(&mut self) {
        self.0.retain(Option::is_some);
    }

    fn begin(&self) -> usize {
        begin_line(&self.live()).unwrap_or(0)
    }

    /// The code lines before `\begin{document}`, read again after each change.
    fn preamble(&self) -> Vec<String> {
        let live = self.live();
        let upto = begin_line(&live).unwrap_or(0);
        code_of(&live[..upto])
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// Every match of `pattern` in the preamble, last first, so changing one leaves the others' places as they were.
    fn found(&self, pattern: &Regex, keep: impl Fn(&Captures) -> bool) -> Vec<Hit> {
        let mut hits: Vec<Hit> = self
            .preamble()
            .iter()
            .enumerate()
            .flat_map(|(n, code)| {
                pattern
                    .captures_iter(code)
                    .filter(|m| keep(m))
                    .map(|m| hit(n, &m))
                    .collect::<Vec<_>>()
            })
            .collect();
        hits.reverse();
        hits
    }

    /// The hit's line with its match replaced; a line left with only spaces (and no comment) is dropped.
    fn splice(&mut self, hit: &Hit, text: &str) {
        let Some(Some(line)) = self.0.get(hit.line) else {
            return;
        };
        let next = format!("{}{text}{}", &line[..hit.start], &line[hit.end..]);
        self.0[hit.line] = if text.is_empty() && js_trim(&next).is_empty() {
            None
        } else {
            Some(next)
        };
    }

    fn drop_all(&mut self, hits: &[Hit]) {
        for h in hits {
            self.splice(h, "");
        }
        self.compact();
    }

    fn insert(&mut self, at: usize, line: String) {
        self.0.insert(at.min(self.0.len()), Some(line));
    }

    /// One line for `pattern`: the first changed to `line` in place, the others dropped; added at `at` when none.
    fn one(
        &mut self,
        pattern: &Regex,
        keep: impl Fn(&Captures) -> bool,
        line: String,
        at: impl FnOnce(&Self) -> usize,
    ) {
        let hits = self.found(pattern, keep);
        if let Some((first, others)) = hits.split_last() {
            self.drop_all(others);
            self.splice(first, &line);
        } else {
            let n = at(self);
            self.insert(n, line);
        }
    }
}

/// The document with xjyutping's lines in its preamble, each changed where it is or added once: the CJK package
/// (swapped for the engine: xeCJK for XeLaTeX, luatexja-fontspec for LuaLaTeX; ctex stays), one main CJK font line
/// and `\usepackage[options]{xjyutping}`. `remove`: without the xjyutping line and `\xjyutpingsetup`, the CJK lines
/// kept. Comments and everything from `\begin{document}` on stay as they are, and so do Windows line ends.
pub fn jyutping_preamble(
    text: &str,
    options: &JyutpingOptions,
    cjk_font: &str,
    engine: JyutpingEngine,
    remove: bool,
) -> Result<String, JyutpingError> {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines = Lines(
        text.split('\n')
            .map(|l| Some(l.strip_suffix('\r').unwrap_or(l).to_owned()))
            .collect(),
    );
    if begin_line(&lines.live()).is_none() {
        return Err(JyutpingError::NoBeginDocument);
    }
    let lua = engine == JyutpingEngine::Lualatex;
    let xjyutping = |m: &Captures| loads(m, "xjyutping");

    // xjyutping in a list with other packages leaves the list (and is written on a line of its own)
    for h in lines.found(&PACKAGE, |m| xjyutping(m) && names(m).len() > 1) {
        let rest: Vec<&str> = h
            .names
            .iter()
            .map(String::as_str)
            .filter(|n| *n != "xjyutping")
            .collect();
        lines.splice(&h, &with_names(&h.text, &rest.join(",")));
    }
    if remove {
        lines.drop_all(&lines.found(&PACKAGE, xjyutping));
        lines.drop_all(&lines.found(&SETUP, |_| true));
        return Ok(lines.live().join(eol));
    }

    // the CJK package, swapped when the engine can't load it
    let mut support = cjk_support(&lines.preamble());
    if let Some((kind, _, Some(h))) = &support {
        let wanted = if lua {
            CjkKind::LuatexjaFontspec
        } else {
            CjkKind::XeCjk
        };
        if *kind != CjkKind::Ctex && *kind != wanted {
            // its options were the old package's
            let next = if h.names.len() == 1 {
                format!("\\usepackage{{{}}}", wanted.name())
            } else {
                let list: Vec<&str> = h
                    .names
                    .iter()
                    .map(|n| if n == kind.name() { wanted.name() } else { n })
                    .collect();
                with_names(&h.text, &list.join(","))
            };
            lines.splice(h, &next);
            support = cjk_support(&lines.preamble());
        }
    }
    let kind = if let Some((kind, _, _)) = support {
        kind
    } else {
        let kind = if lua {
            CjkKind::LuatexjaFontspec
        } else {
            CjkKind::XeCjk
        };
        let at = lines.begin();
        lines.insert(at, format!("\\usepackage{{{}}}", kind.name()));
        kind
    };

    // one font line, then the package line, likewise
    lines.one(
        &FONT,
        |_| true,
        font_line(cjk_font, kind, None),
        |l| cjk_support(&l.preamble()).map_or(l.begin(), |(_, n, _)| n + 1),
    );
    lines.one(&PACKAGE, xjyutping, package_line(options), Lines::begin);
    Ok(lines.live().join(eol))
}

/// What auto mode adds before `\begin{document}`: the CJK package and font when the document has none, and
/// xjyutping. `font_dir`: where the bundled fonts are, for a bundled (or the default) font's `Path=`.
pub fn auto_additions(
    text: &str,
    options: &JyutpingOptions,
    cjk_font: &str,
    engine: JyutpingEngine,
    font_dir: Option<&Path>,
) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let codes = preamble_codes(&lines);
    let mut out = Vec::new();
    let kind = if let Some((kind, _, _)) = cjk_support(&codes) {
        kind
    } else {
        let kind = if engine == JyutpingEngine::Lualatex {
            CjkKind::LuatexjaFontspec
        } else {
            CjkKind::XeCjk
        };
        out.push(format!("\\usepackage{{{}}}", kind.name()));
        kind
    };
    if !codes.iter().any(|code| FONT.is_match(code)) {
        // \setmainjfont is luatexja-fontspec's
        if kind == CjkKind::Luatexja {
            out.push("\\usepackage{luatexja-fontspec}".to_owned());
        }
        out.push(font_line(cjk_font, kind, font_dir));
    }
    out.push(package_line(options));
    out.concat()
}
