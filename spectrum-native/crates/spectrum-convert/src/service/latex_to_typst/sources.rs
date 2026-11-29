//! What a LaTeX to Typst conversion reads from the project before it converts (2.8's
//! `convertService.js`): the preamble with its `\input`s, the files the new project keeps, the
//! Typst drawings its PDFs came from, the author and the bibliography style.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::js::trim;
use crate::latex_read::{floor_char, without_comments};
use crate::tex::{basename, join, normalize, read_rel};
use crate::to_typst::re::{all, exec, g, js, opt, re, replace, replace_first, slice, span, test};
use crate::to_typst::{Drawn, Facts};

/// The preamble with the files its `\input` lines name put in their places, one level deep.
pub(super) fn preamble_with_inputs(
    root: &Path,
    main_dir: &str,
    preamble: &str,
    files: &BTreeSet<String>,
) -> String {
    let mut out = String::new();
    let mut last = 0;
    // 2.8 read each \input's place in the preamble without its comments, and so do we
    for m in all(re!(r"\\input\s*\{([^}]+)\}"), &without_comments(preamble)) {
        let (start, end) = span(&m);
        let name = trim(g(&m, 1));
        let name = if test(re!(r"\.\w+$"), name) {
            name.to_owned()
        } else {
            format!("{name}.tex")
        };
        let rel = [join(main_dir, &name), normalize(&name)]
            .into_iter()
            .find(|f| files.contains(f));
        out.push_str(slice(preamble, last, start));
        out.push_str(&rel.and_then(|rel| read_rel(root, &rel)).unwrap_or_default());
        last = end;
    }
    out.push_str(&preamble[floor_char(preamble, last)..]);
    out
}

/// The project's files that the converted one keeps: images, data, fonts and the composer's
/// diagrams, not TeX's own (TeX sources and what a build writes). docs: the project's LaTeX files.
pub(super) fn keeps(rel: &str, docs: &BTreeSet<String>) -> bool {
    if rel.starts_with("diagrams/") {
        return !test(re!(r"(?i)\.(?:aux|log|synctex\.gz)$"), rel);
    }
    if test(
        re!(
            r"(?i)\.(?:tex|ltx|sty|cls|bst|bbx|cbx|bbl|aux|log|out|toc|lof|lot|blg|bcf|fls|fdb_latexmk|synctex|idx|ind|ilg|nav|snm|vrb|xdv|run\.xml|synctex\.gz|bib)$"
        ),
        rel,
    ) {
        return false;
    }
    // a document's own PDF, beside its .tex
    let pdf = re!(r"(?i)\.pdf$");
    !(test(pdf, rel) && docs.contains(&replace_first(pdf, rel, |_| ".tex".to_owned())))
}

/// A figure's body as markup for a page of its own: content as it is, code (rect(…), a call) as
/// `#code`.
fn content_of_body(body: &str) -> String {
    let v = trim(body);
    if v.starts_with('[') {
        let mut inner = v.chars();
        inner.next();
        inner.next_back();
        inner.as_str().to_owned()
    } else {
        format!("#{v}")
    }
}

/// Whether a drawing's body uses a name its file imports or defines (a package's function, the
/// document's own `#let`), which the document converted back no longer has, so the figure includes
/// the file rather than the body.
fn drawing_needs(text: &str, body: &str) -> bool {
    let mut names: Vec<String> = all(re!(r"(?m)^#let\s+([A-Za-z_][\w-]*)"), text)
        .iter()
        .map(|m| g(m, 1).to_owned())
        .collect();
    for m in all(
        re!(r#"(?m)^#import\s+"([^"\n]*)"(?:[ \t]*:[ \t]*([^\n]*))?"#),
        text,
    ) {
        let items = opt(&m, 2).map(|rest| {
            let code = replace_first(re!(r"//.*$"), rest, |_| String::new());
            trim(&code).to_owned()
        });
        match items.filter(|items| !items.is_empty()) {
            Some(items) if items.starts_with('*') => return true,
            Some(items) => names.extend(items.split(',').filter_map(|item| {
                re!(r"\s+as\s+")
                    .split(trim(item))
                    .map_while(Result::ok)
                    .last()
                    .map(str::to_owned)
            })),
            None => {
                let from = g(&m, 1);
                names.push(match exec(re!(r"^@[^/]+/([^:]+)"), from) {
                    Some(package) => g(&package, 1).to_owned(),
                    None => basename(from, ".typ").to_owned(),
                });
            }
        }
    }
    names.iter().filter(|name| !name.is_empty()).any(|name| {
        let uses = js(&format!(
            r"(?<![\w.-]){}(?![\w-])",
            fancy_regex::escape(name)
        ));
        test(&uses, body)
    })
}

/// What each PDF with a Typst drawing beside it was drawn from: the figure's own drawing, as the
/// record has it, when the file is still as the converter wrote it, or a file a figure can
/// include (one that sets its page only when compiled on its own).
pub(super) fn typst_sources(
    root: &Path,
    files: &BTreeSet<String>,
    record: Option<&Value>,
) -> BTreeMap<String, Drawn> {
    let mut out = BTreeMap::new();
    let extension = re!(r"(?i)\.typ$");
    let pictures = record
        .and_then(|r| r.get("pictures"))
        .and_then(Value::as_array);
    for typ in files {
        let pdf = replace_first(extension, typ, |_| ".pdf".to_owned());
        if !test(extension, typ) || !files.contains(&pdf) {
            continue;
        }
        let text = read_rel(root, typ).unwrap_or_default();
        let drawn = pictures.and_then(|list| {
            list.iter()
                .filter(|p| p.get("source").and_then(Value::as_str) == Some(typ.as_str()))
                .find_map(|p| p.get("body").and_then(Value::as_str))
        });
        let end = |text: &str| text.trim_end_matches(crate::js::is_space).to_owned();
        match drawn {
            Some(body)
                if end(&text).ends_with(&end(&content_of_body(body)))
                    && !drawing_needs(&text, body) =>
            {
                out.insert(pdf, Drawn::Body(body.to_owned()));
            }
            _ => {
                if !test(
                    re!(r"(?m)^\s*#set\s+page\((?![^\n]*\bif\s+sys\.inputs)"),
                    &text,
                ) && !test(re!(r"(?m)^\s*#bibliography\("), &text)
                {
                    out.insert(pdf, Drawn::Include(typ.clone()));
                }
            }
        }
    }
    out
}

/// The document's author as plain text for `#set document`: the PDF's author, else the first line
/// of `\author`.
pub(super) fn plain_author(facts: &Facts) -> Option<String> {
    let from = facts.pdf_author.as_ref().or(facts.author.as_ref())?;
    let first = re!(r"\\\\|\\and\b")
        .split(from)
        .map_while(Result::ok)
        .next()
        .unwrap_or("");
    let text = replace(re!(r"\\[A-Za-z]+\*?(?:\[[^\]]*\])?"), first, |_| {
        " ".to_owned()
    });
    let text = replace(re!(r"[{}~]"), &text, |_| " ".to_owned());
    let text = replace(re!(r"\s+"), &text, |_| " ".to_owned());
    Some(trim(&text).to_owned()).filter(|author| !author.is_empty())
}

/// The Typst bibliography style for biblatex's (the CSL styles Typst has for them), APA when there
/// is none; None when Typst has no match.
pub(super) fn typst_bib_style(style: Option<&str>) -> Option<&'static str> {
    let known = |style: &str| {
        Some(match style {
            "apa" => "apa",
            "ieee" | "numeric" | "numeric-comp" => "ieee",
            "nature" => "nature",
            "authoryear" | "chicago-authordate" => "chicago-author-date",
            "mla" => "mla",
            "vancouver" => "vancouver",
            "harvard" => "harvard-cite-them-right",
            _ => return None,
        })
    };
    match style.filter(|s| !s.is_empty()) {
        None => Some("apa"),
        Some(style) => known(style).or_else(|| known(style.split('-').next().unwrap_or(style))),
    }
}
