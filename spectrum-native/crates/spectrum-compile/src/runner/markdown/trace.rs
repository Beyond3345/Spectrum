//! A Markdown document's diagnostics, placed in its .md files as 2.8's `markdownService.js` placed them: an error
//! in the generated LaTeX or Typst is traced back to the .md line by matching its words, as a PDF jump finds its
//! line; pandoc's own errors and warnings and the characters a font has no glyph for are read from the log.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::{Diagnostic, DiagnosticKind, Severity};

/// One file of the document: the .md, or a file its front matter's `include:` names.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub(crate) abs: PathBuf,
    /// From the project's folder, with `/`.
    pub(crate) file: String,
    pub(crate) text: String,
}

static LOCATED_TEX: LazyLock<Regex> =
    LazyLock::new(|| crate::regex(r"^(?:\./)?(.+?\.(?:tex|sty|cls|bbl)):(\d+):\s*(.*)$"));
static PANDOC_AT: LazyLock<Regex> =
    LazyLock::new(|| crate::regex(r#"(?i)at\s+"([^"]*)"\s+\(line\s+(\d+),?\s+column\s+(\d+)\)"#));
static BANNER: LazyLock<Regex> = LazyLock::new(|| {
    crate::regex(r"(?i)^(?:This is (?:pdf|Xe|LuaHB|Lua|e-)?TeX, Version|note: (?:Re)?running TeX)")
});
static TECTONIC: LazyLock<Regex> =
    LazyLock::new(|| crate::regex(r"^warning: (?:\./)?[^\s:]+:(\d+): (.*)$"));
static WARNING: LazyLock<Regex> =
    LazyLock::new(|| crate::regex(r"^(?:LaTeX|Package (\S+)|Class (\S+))(?: \w+)? Warning: (.*)$"));
static BOX: LazyLock<Regex> = LazyLock::new(|| {
    crate::regex(
        r"^((?:Over|Under)full \\[hv]box .*?)(?: (?:in paragraph |in alignment |detected )?at lines? (\d+)(?:--\d+)?)?$",
    )
});
static MISSING: LazyLock<Regex> = LazyLock::new(|| {
    crate::regex(
        r"(?m)^Missing character: There is no .+? \(U\+([0-9A-F]+)\)(?: in font (.+?)!)?\s*$",
    )
});
static UNREPRESENTED: LazyLock<Regex> = LazyLock::new(|| {
    crate::regex(
        r#"(?m)^warning: could not represent character ".+?" \(0x([0-9a-f]+)\) in font "(.+?)"$"#,
    )
});

fn place(
    severity: Severity,
    message: impl Into<String>,
    file: &str,
    at: Option<(u32, u32)>,
    kind: DiagnosticKind,
) -> Diagnostic {
    Diagnostic {
        path: Some(PathBuf::from(file)),
        line: at.map(|(line, _)| line),
        column: at.map(|(_, column)| column),
        severity,
        message: message.into(),
        kind,
        context: None,
    }
}

fn line_count(text: &str) -> u32 {
    u32::try_from(text.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

/// pandoc's own errors at a line and column in a .md: at "file" (line N, column M), not the YAML parser's line
/// that may follow, which counts from the front matter.
pub(crate) fn pandoc_errors(log: &str, main_rel: &str, parts: &[Part]) -> Vec<Diagnostic> {
    log.lines()
        .filter_map(|line| {
            let m = PANDOC_AT.captures(line)?;
            let file = parts
                .iter()
                .find(|p| p.abs == Path::new(&m[1]))
                .map_or(main_rel, |p| p.file.as_str());
            let at = (m[2].parse().ok()?, m[3].parse().ok()?);
            Some(place(
                Severity::Error,
                line.trim(),
                file,
                Some(at),
                DiagnosticKind::General,
            ))
        })
        .collect()
}

/// The words of a generated line, without TeX commands, braces or Typst markup, to look for in the .md.
fn words_of(line: &str) -> Vec<String> {
    let text = crate::regex(r"\\(?:[a-zA-Z@]+\*?|.)").replace_all(line, " ");
    let text = crate::regex(r"#[A-Za-z][\w-]*(?:\([^)]*\))?").replace_all(&text, " ");
    let text = crate::regex(r"[{}\[\]$*_`<>]").replace_all(&text, " ");
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Each diagnostic's line in the generated text, traced to the .md by its words: any run of six (then four) of the
/// generated line's words, read past commands and markup on both sides (so a line holding the faulty `\command`
/// still matches) and across the .md's line breaks, which pandoc rewraps. The .md line the run starts on, or no
/// line when no run is there. A diagnostic repeated by a later pass is listed once.
pub(crate) fn trace(
    diagnostics: Vec<Diagnostic>,
    generated: &str,
    parts: &[Part],
    main_rel: &str,
) -> Vec<Diagnostic> {
    let generated: Vec<&str> = generated.lines().collect();
    let source: Vec<(String, u32, &str)> = parts
        .iter()
        .flat_map(|p| {
            p.text.lines().zip(1u32..).flat_map(move |(line, n)| {
                words_of(line)
                    .into_iter()
                    .map(move |w| (w, n, p.file.as_str()))
            })
        })
        .collect();
    let find_run = |run: &[String]| {
        source
            .windows(run.len())
            .find(|window| window.iter().zip(run).all(|(s, w)| s.0 == *w))
            .map(|window| (window[0].2, window[0].1))
    };
    let mut seen = HashSet::new();
    diagnostics
        .into_iter()
        .map(|d| {
            let line = d
                .line
                .and_then(|n| generated.get(usize::try_from(n).ok()?.checked_sub(1)?))
                .filter(|l| !l.is_empty());
            let words = line.map(|l| words_of(l)).unwrap_or_default();
            let found = [6, 4]
                .into_iter()
                .find_map(|count| words.windows(count).find_map(&find_run));
            let (file, at) = match found {
                Some((file, line)) => (file, Some((line, 1))),
                None => (main_rel, None),
            };
            Diagnostic {
                path: Some(PathBuf::from(file)),
                line: at.map(|a| a.0),
                column: at.map(|a| a.1),
                ..d
            }
        })
        .filter(|d| {
            seen.insert((
                d.severity == Severity::Error,
                d.message.clone(),
                d.path.clone(),
                d.line,
            ))
        })
        .collect()
}

/// The TeX errors that name the generated file with a line.
pub(crate) fn latex_diagnostics(log: &str, generated_name: &str) -> Vec<Diagnostic> {
    log.lines()
        .filter_map(|line| {
            let m = LOCATED_TEX.captures(line)?;
            let name = Path::new(&m[1]).file_name()?.to_string_lossy().into_owned();
            (name == generated_name).then(|| Diagnostic {
                path: Some(PathBuf::from(&m[1])),
                line: m[2].parse().ok(),
                column: None,
                severity: Severity::Error,
                message: m[3].trim().to_owned(),
                kind: DiagnosticKind::General,
                context: None,
            })
        })
        .collect()
}

/// The log's lines with TeX's wrapping at 79 columns undone, which `LuaTeX` counts in bytes (a Korean letter is
/// three).
fn unwrapped(log: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut carry = String::new();
    for line in log.lines() {
        carry.push_str(line);
        if line.encode_utf16().count() == 79 || line.len() == 79 {
            continue;
        }
        out.push(std::mem::take(&mut carry));
    }
    if !carry.is_empty() {
        out.push(carry);
    }
    out
}

/// The unwrapped lines from the last TeX pass's banner on (Tectonic: its last "note: Running TeX"), as an
/// earlier pass's warnings are repeats or stale.
fn last_pass(log: &str) -> Vec<String> {
    let mut lines = unwrapped(log);
    if let Some(start) = lines.iter().rposition(|l| BANNER.is_match(l)) {
        lines.drain(..start);
    }
    lines
}

fn warning_kind(message: &str) -> DiagnosticKind {
    if message.starts_with("Reference") {
        DiagnosticKind::UndefinedReference
    } else if message.starts_with("Citation") {
        DiagnosticKind::UndefinedCitation
    } else {
        DiagnosticKind::General
    }
}

/// `LaTeX`'s warnings in the last pass, each at its line in the generated file where it gives one (" on input line
/// N", a bad box's "at lines N--M", Tectonic's `warning: file:N:`), with that part of the message dropped as the
/// line is the .md's once traced; and the errors TeX writes without a file, at their "l.N" line.
pub(crate) fn latex_warnings(log: &str) -> Vec<Diagnostic> {
    let lines = last_pass(log);
    let mut out = Vec::new();
    let unplaced = |severity, message: String, line: Option<u32>, kind| Diagnostic {
        path: None,
        line,
        column: None,
        severity,
        message,
        kind,
        context: None,
    };
    let mut i = 0;
    while i < lines.len() {
        let mut text = lines[i].clone();
        let mut line: Option<u32> = None;
        let tectonic = TECTONIC.captures(&lines[i]);
        // Tectonic's located warnings only, as for a LaTeX document: its others are about Tectonic itself
        let skip = text.starts_with("warning: ")
            && tectonic
                .as_ref()
                .is_none_or(|t| t[2].trim().is_empty() || t[2].starts_with("Missing character"));
        if skip {
            i += 1;
            continue;
        }
        if let Some(t) = &tectonic {
            line = t[1].parse().ok();
            t[2].clone_into(&mut text);
        }
        if let Some(w) = WARNING.captures(&text) {
            // a package's warning goes on over lines starting "(name)"
            let package = w.get(1).or_else(|| w.get(2)).map(|m| m.as_str().to_owned());
            let mut message = w[3].to_owned();
            if let Some(package) = &package {
                let lead = format!("({package})");
                while lines.get(i + 1).is_some_and(|next| next.starts_with(&lead)) {
                    i += 1;
                    message.push(' ');
                    message.push_str(lines[i][lead.len()..].trim());
                }
            }
            let at = crate::regex(r" on input line (\d+)\.?")
                .captures(&message)
                .and_then(|c| c[1].parse().ok());
            let message = crate::regex(r" on input line \d+")
                .replace(&message, "")
                .trim()
                .to_owned();
            let kind = warning_kind(&message);
            out.push(unplaced(Severity::Warning, message, line.or(at), kind));
        } else if let Some(b) = BOX.captures(&text) {
            let at = b.get(2).and_then(|m| m.as_str().parse().ok());
            out.push(unplaced(
                Severity::Warning,
                b[1].to_owned(),
                line.or(at),
                DiagnosticKind::BadBox,
            ));
        } else if tectonic.is_some() {
            out.push(unplaced(
                Severity::Warning,
                text,
                line,
                DiagnosticKind::General,
            ));
        } else if let Some(error) = text.strip_prefix("! ")
            && !crate::regex(r"^! (?:Emergency stop|==> Fatal error)").is_match(&text)
        {
            let at = lines.iter().skip(i + 1).take(7).find_map(|next| {
                crate::regex(r"^l\.(\d+)")
                    .captures(next)
                    .and_then(|c| c[1].parse().ok())
            });
            out.push(unplaced(
                Severity::Error,
                error.trim().to_owned(),
                at,
                DiagnosticKind::General,
            ));
        }
        i += 1;
    }
    out
}

/// The file and line of the first `at` (`@key`) in the parts not followed by more of a key.
fn line_of<'a>(parts: &'a [Part], at: &str) -> Option<(&'a str, u32)> {
    let key_char = |c: char| c.is_ascii_alphanumeric() || c == '_';
    parts.iter().find_map(|p| {
        p.text.match_indices(at).find_map(|(found, _)| {
            let rest = &p.text[found + at.len()..];
            let run: String = rest
                .chars()
                .take_while(|&c| key_char(c) || ":.+-".contains(c))
                .collect();
            (!run.chars().any(key_char)).then(|| (p.file.as_str(), line_count(&p.text[..found])))
        })
    })
}

/// pandoc's `[WARNING]` lines as warnings, each once: a citation with no entry at the line that first cites the
/// key, which the PDF otherwise shows only as (key?), and a reference to no label (the crossref filter's) at the
/// line that makes it.
pub(crate) fn pandoc_warnings(log: &str, parts: &[Part], main_rel: &str) -> Vec<Diagnostic> {
    let mut messages: Vec<&str> = Vec::new();
    for m in crate::regex(r"(?m)^\[WARNING\] (.+)$").captures_iter(log) {
        let message = m.get(1).map_or("", |m| m.as_str()).trim();
        if !messages.contains(&message) {
            messages.push(message);
        }
    }
    let at = |key: &str| line_of(parts, &format!("@{key}"));
    messages
        .into_iter()
        .map(|message| {
            if let Some(r) = crate::regex(r"^Nothing is labelled \S+ for the reference @(\S+)\.$")
                .captures(message)
            {
                let (file, line) = at(&r[1]).unwrap_or((main_rel, 0));
                let place_at = (line > 0).then_some((line, 1));
                return place(
                    Severity::Warning,
                    message,
                    file,
                    place_at,
                    DiagnosticKind::UndefinedReference,
                );
            }
            if let Some(c) = crate::regex(r"^Citeproc: citation (\S+) not found").captures(message)
            {
                let (file, line) = at(&c[1]).unwrap_or((main_rel, 0));
                return place(
                    Severity::Warning,
                    spectrum_core::notice_fill(
                        spectrum_core::notices::compile::Key::CitationMissing,
                        &[("key", &&c[1])],
                    ),
                    file,
                    (line > 0).then_some((line, 1)),
                    DiagnosticKind::UndefinedCitation,
                );
            }
            place(
                Severity::Warning,
                message,
                main_rel,
                None,
                DiagnosticKind::General,
            )
        })
        .collect()
}

/// A font as TeX's "Missing character" line names it (`[lmroman10-regular]:+tlig;`,
/// `NotoSerifSC-Regular.otf/OT:…`, or a path).
fn font_name(font: &str) -> String {
    let name = crate::regex(r"^\[([^\]]*)\].*$").replace(font, "$1");
    let name = crate::regex(r"/(?:OT|AAT|GR|ICU)?:.*$").replace(&name, "");
    let name = name
        .strip_prefix("name:")
        .unwrap_or(&name)
        .replace('\\', "/");
    name.rsplit('/').next().unwrap_or_default().to_owned()
}

/// One warning for each font that had no glyph for some characters, which TeX leaves out of the PDF without an
/// error (Chinese in pandoc's Latin Modern, Korean in the bundled Chinese font), naming the characters and the
/// font, at the .md line where the first of them is.
pub(crate) fn missing_glyphs(log: &str, parts: &[Part], main_rel: &str) -> Vec<Diagnostic> {
    let text = unwrapped(log).join("\n");
    let mut fonts: Vec<(String, Vec<char>)> = Vec::new();
    let found = MISSING
        .captures_iter(&text)
        .chain(UNREPRESENTED.captures_iter(&text));
    for m in found {
        let Some(ch) = u32::from_str_radix(&m[1], 16).ok().and_then(char::from_u32) else {
            continue;
        };
        let font = m.get(2).map(|f| font_name(f.as_str())).unwrap_or_default();
        let slot = if let Some(k) = fonts.iter().position(|(f, _)| *f == font) {
            k
        } else {
            fonts.push((font, Vec::new()));
            fonts.len() - 1
        };
        if !fonts[slot].1.contains(&ch) {
            fonts[slot].1.push(ch);
        }
    }
    fonts
        .into_iter()
        .map(|(font, chars)| {
            let shown: Vec<String> = chars.iter().take(12).map(char::to_string).collect();
            let more = if chars.len() > 12 {
                format!(" and {} more", chars.len() - 12)
            } else {
                String::new()
            };
            let korean = chars
                .iter()
                .any(|c| crate::regex(r"\p{Hangul}").is_match(&c.to_string()));
            let advice = if korean {
                let suggestion = if cfg!(windows) {
                    "Malgun Gothic"
                } else {
                    "Apple SD Gothic Neo"
                };
                format!(
                    "Spectrum’s Chinese fonts have no Korean letters: name a Korean font in the front matter, such as CJKmainfont: {suggestion}."
                )
            } else {
                "Name a font that has them in the front matter: mainfont, or CJKmainfont for Chinese, Japanese or Korean.".to_owned()
            };
            let which = if font.is_empty() {
                "The font".to_owned()
            } else {
                format!("The font {font}")
            };
            let them = if chars.len() == 1 { "it" } else { "them" };
            let message = format!(
                "{which} has no {}{more}, so the PDF leaves {them} out. {advice}",
                shown.join(" ")
            );
            let first = chars.first().copied().unwrap_or_default();
            let (file, at) = parts
                .iter()
                .find_map(|p| {
                    p.text
                        .find(first)
                        .map(|k| (p.file.as_str(), Some((line_count(&p.text[..k]), 1))))
                })
                .unwrap_or((main_rel, None));
            place(Severity::Warning, message, file, at, DiagnosticKind::General)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_md(text: &str) -> Vec<Part> {
        vec![Part {
            abs: PathBuf::from("/p/main.md"),
            file: "main.md".into(),
            text: text.into(),
        }]
    }

    fn generated_error(line: u32) -> Diagnostic {
        Diagnostic {
            path: Some(PathBuf::from("main.md.tex")),
            line: Some(line),
            column: None,
            severity: Severity::Error,
            message: "Undefined control sequence.".into(),
            kind: DiagnosticKind::General,
            context: None,
        }
    }

    fn at(d: &Diagnostic) -> (Option<&str>, Option<u32>, Option<u32>) {
        (d.path.as_deref().and_then(Path::to_str), d.line, d.column)
    }

    #[test]
    fn every_pattern_compiles() {
        for re in [
            &LOCATED_TEX,
            &PANDOC_AT,
            &BANNER,
            &TECTONIC,
            &WARNING,
            &BOX,
            &MISSING,
            &UNREPRESENTED,
        ] {
            let _ = re.is_match("");
        }
    }

    #[test]
    fn generated_lines_are_traced_back_to_their_md_lines() {
        let parts = main_md("# Title\n\nA first paragraph.\n\nThe line that fails here.\n");
        let traced = trace(
            vec![generated_error(3)],
            "first\nsecond\nThe line that fails here.\n",
            &parts,
            "main.md",
        );
        assert_eq!(traced.len(), 1);
        assert_eq!(at(&traced[0]), (Some("main.md"), Some(5), Some(1)));
        assert_eq!(traced[0].message, "Undefined control sequence.");
    }

    #[test]
    fn a_rewrapped_line_with_the_faulty_command_is_traced_and_repeats_listed_once() {
        let parts = main_md(
            "# One\n\nSome text here for the first paragraph.\n\nThe value is \\badcommand{x} in this\nsentence of the document.\n",
        );
        let generated = "\\section{One}\\label{one}\n\nSome text here for the first paragraph.\n\nThe value is \\badcommand{x} in this sentence of the document.\n";
        let traced = trace(
            vec![generated_error(5), generated_error(5)],
            generated,
            &parts,
            "main.md",
        );
        assert_eq!(traced.len(), 1);
        assert_eq!(at(&traced[0]), (Some("main.md"), Some(5), Some(1)));
        // no run of words: the .md, without a line
        let lost = trace(vec![generated_error(1)], "\\maketitle\n", &parts, "main.md");
        assert_eq!(at(&lost[0]), (Some("main.md"), None, None));
    }

    #[test]
    fn an_included_part_is_named() {
        let mut parts = main_md("# Main\n\nIntro text.\n");
        parts.push(Part {
            abs: PathBuf::from("/p/ch/two.md"),
            file: "ch/two.md".into(),
            text: "Words in the second part of the book.\n".into(),
        });
        let traced = trace(
            vec![generated_error(2)],
            "x\nWords in the second part of the book.\n",
            &parts,
            "main.md",
        );
        assert_eq!(at(&traced[0]), (Some("ch/two.md"), Some(1), Some(1)));
        let log = "Error at \"/p/ch/two.md\" (line 3, column 7): unexpected\n";
        assert_eq!(
            at(&pandoc_errors(log, "main.md", &parts)[0]),
            (Some("ch/two.md"), Some(3), Some(7))
        );
    }

    #[test]
    fn missing_glyphs_are_one_warning_a_font() {
        let log = "Missing character: There is no 本 (U+672C) in font [lmroman10-regular]:mapping=tex-text;!\nMissing character: There is no 報 (U+5831) in font [lmroman10-regular]:mapping=tex-text;!\nMissing character: There is no 本 (U+672C) in font [lmroman10-regular]:mapping=tex-text;!\nMissing character: There is no 한 (U+D55C) in font NotoSerifSC-Regular.otf/OT:script=hani;language=dflt;!\n";
        let parts = main_md("# One\n\nIn Chinese: 本報告.\n\n한국어\n");
        let found = missing_glyphs(log, &parts, "main.md");
        assert_eq!(found.len(), 2);
        let (latin, korean) = (&found[0], &found[1]);
        assert_eq!(latin.severity, Severity::Warning);
        assert_eq!(latin.line, Some(3));
        assert!(
            latin.message.starts_with(
                "The font lmroman10-regular has no 本 報, so the PDF leaves them out."
            )
        );
        assert!(latin.message.contains("CJKmainfont"));
        assert_eq!(korean.line, Some(5));
        assert!(
            korean
                .message
                .starts_with("The font NotoSerifSC-Regular.otf has no 한, ")
        );
        assert!(
            korean.message.contains("no Korean letters")
                && korean.message.contains("CJKmainfont: ")
        );
        assert_eq!(
            missing_glyphs("All fine.\n", &main_md(""), "main.md").len(),
            0
        );
    }

    #[test]
    fn pandoc_warnings_are_listed_once_a_missing_citation_at_its_line() {
        let log = "[WARNING] Citeproc: citation fig:example not found\n[WARNING] Citeproc: citation fig:example not found\n[WARNING] Something else\n";
        let parts = main_md("# One\n\nSee @fig:examples and\n@fig:example.\n");
        let found = pandoc_warnings(log, &parts, "main.md");
        assert_eq!(found.len(), 2);
        assert_eq!(
            found[0].message,
            "No entry in the bibliography for the citation @fig:example."
        );
        assert_eq!(at(&found[0]), (Some("main.md"), Some(4), Some(1)));
        assert_eq!(found[0].kind, DiagnosticKind::UndefinedCitation);
        assert_eq!(found[1].message, "Something else");
        assert_eq!(at(&found[1]), (Some("main.md"), None, None));
    }

    #[test]
    fn tex_errors_in_a_generated_file_with_a_space_are_placed() {
        let found = latex_diagnostics(
            "./my notes.md.tex:5: Undefined control sequence.\n",
            "my notes.md.tex",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(at(&found[0]), (Some("my notes.md.tex"), Some(5), None));
        assert_eq!(found[0].message, "Undefined control sequence.");
    }

    #[test]
    fn a_yaml_error_is_placed_once_at_pandoc_s_line() {
        let log = "Error parsing YAML metadata at \"main.md\" (line 5, column 1):\nYAML parse exception at line 2, column 6,\nwhile parsing a flow sequence:\n";
        let found = pandoc_errors(log, "main.md", &[]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].line, found[0].column), (Some(5), Some(1)));
    }

    #[test]
    fn latex_warnings_come_from_the_last_pass_at_their_lines() {
        let pass = |reference: &str| {
            [
                "This is XeTeX, Version 3.141592653-2.6-0.999998 (TeX Live 2026) (preloaded format=xelatex)".to_owned(),
                format!("LaTeX Warning: Reference `{reference}' on page 1 undefined on input line 103."),
                "Package natbib Warning: Citation `x' on page 1 undefined on input line".to_owned(),
                "(natbib)                 7.".to_owned(),
                "Overfull \\hbox (12.5pt too wide) in paragraph at lines 108--109".to_owned(),
                "! File ended while scanning use of \\frac.".to_owned(),
                "<inserted text>".to_owned(),
                "l.110 ".to_owned(),
                "warning: main.md.tex:111: Something Tectonic located".to_owned(),
                "warning: accessing absolute path `/x`; build may not be reproducible".to_owned(),
                "Transcript written on main.md.log.".to_owned(),
            ]
            .join("\n")
        };
        let found = latex_warnings(&format!("{}\n{}", pass("stale"), pass("fig:none")));
        let got: Vec<(Severity, &str, Option<u32>)> = found
            .iter()
            .map(|d| (d.severity, d.message.as_str(), d.line))
            .collect();
        assert_eq!(
            got,
            [
                (
                    Severity::Warning,
                    "Reference `fig:none' on page 1 undefined.",
                    Some(103)
                ),
                (
                    Severity::Warning,
                    "Citation `x' on page 1 undefined.",
                    Some(7)
                ),
                (
                    Severity::Warning,
                    "Overfull \\hbox (12.5pt too wide)",
                    Some(108)
                ),
                (
                    Severity::Error,
                    "File ended while scanning use of \\frac.",
                    Some(110)
                ),
                (Severity::Warning, "Something Tectonic located", Some(111)),
            ]
        );
        assert_eq!(found[2].kind, DiagnosticKind::BadBox);
    }

    #[test]
    fn font_names_from_tex_s_lines() {
        assert_eq!(
            font_name("[lmroman10-regular]:mapping=tex-text;"),
            "lmroman10-regular"
        );
        assert_eq!(
            font_name("NotoSerifSC-Regular.otf/OT:script=hani;"),
            "NotoSerifSC-Regular.otf"
        );
        assert_eq!(font_name("name:C:\\Fonts\\x.ttf"), "x.ttf");
    }
}
