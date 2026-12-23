//! The checks of the conversion design's section 6.2 for a LaTeX to Typst conversion (2.8's
//! `checkLatexToTypst`): it compiles, and the labels, references, citations, numbered equations,
//! floats and words came through.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::latex_read::{environments, splice};
use crate::service::checks::{
    CheckMessage, Checks, Count, FLOAT_KINDS, LabelCheck, WordCheck, coverage, latex_floats,
    latex_prose, lost_words, mask_typst, numbered_equations, tally, use_check, without_raw,
    words_of,
};
use crate::service::compile::{ConvertOptions, compile_scratch, typst_query};
use crate::to_typst::re::{all, g, opt, re, replace, span};
use crate::to_typst::{REFERENCE_NAMES, typst_label};

/// What the checks of a LaTeX to Typst conversion need, kept so they can run again on a copy of
/// the new project whose files have changed since (as the AI tidying asks).
#[derive(Debug, Clone)]
pub(crate) struct Recheck {
    /// The converted main file.
    pub out: String,
    /// Every converted file, the main one first.
    pub outs: Vec<String>,
    /// The whole LaTeX document, its `\input` and `\include` files in place, comments gone.
    pub whole: String,
    pub theorems: Vec<String>,
    /// A report or a book, whose top-level sections are chapters.
    pub report: bool,
    pub labels: Vec<String>,
    pub bib_keys: BTreeSet<String>,
    pub unknown_text: Vec<String>,
    pub title_text: Option<String>,
}

fn spaces(length: usize) -> String {
    " ".repeat(length)
}

/// A Typst text with each `#include "/x.typ"` of the converted files put in its place.
fn typst_whole(files: &[(String, String)]) -> String {
    fn expand(text: &str, files: &[(String, String)], depth: usize) -> String {
        replace(re!(r#"#include\s+"/?([^"]+)""#), text, |m| {
            match files.iter().find(|(out, _)| out == g(m, 1)) {
                Some((_, typst)) if depth < 10 => expand(typst, files, depth + 1),
                _ => g(m, 0).to_owned(),
            }
        })
    }
    files
        .first()
        .map_or(String::new(), |(_, typst)| expand(typst, files, 0))
}

/// masked cut where pattern matches in original, which is as long.
fn cut<'m>(masked: &'m str, original: &str, pattern: &fancy_regex::Regex) -> Vec<&'m str> {
    let mut at = vec![0];
    at.extend(all(pattern, original).iter().map(|m| span(m).0));
    at.iter()
        .enumerate()
        .map(|(i, start)| {
            let end = at.get(i + 1).copied().unwrap_or(masked.len());
            crate::to_typst::re::slice(masked, *start, end)
        })
        .collect()
}

impl Recheck {
    /// The checks again on dir, a copy of the new project whose files may have changed.
    pub(crate) async fn run(&self, dir: &Path, options: &ConvertOptions) -> Checks {
        let files: Vec<(String, String)> = self
            .outs
            .iter()
            .map(|out| {
                let text = crate::tex::read_rel(dir, out).unwrap_or_default();
                (out.clone(), text)
            })
            .collect();
        self.check(dir, &files, options).await
    }

    /// The words of the LaTeX against the Typst's: by top-level section where the two have as
    /// many, else for the whole document. The LaTeX's own, the text of its unknown commands too,
    /// without the names before a reference that Typst prints itself.
    fn words(&self, typst: &str) -> WordCheck {
        let body = &self.whole[self.whole.find("\\begin{document}").unwrap_or(0)..];
        // and without a long table's rows repeated on each page, which Typst repeats itself
        let once = splice(body, &environments(body, &["xltabular"]), |env| {
            replace(
                re!(
                    r"\\endfirsthead[\s\S]*?(?=\\endhead)|\\endhead[\s\S]*?(?=\\endfoot(?![A-Za-z]))"
                ),
                &body[env.start..env.end],
                |m| spaces(g(m, 0).len()),
            )
        });
        let named = replace(
            re!(&format!(
                r"{REFERENCE_NAMES}(?=(?:~|\s+)\\(?:ref|eqref)\{{)"
            )),
            &once,
            |m| spaces(g(m, 0).len()),
        );
        let source_masked = latex_prose(&named, &self.unknown_text);
        // #title() prints the document's title
        let shown = match self.title_text.as_deref().filter(|t| !t.is_empty()) {
            Some(title) => replace(re!(r"(?<![\w.-])title\(\)"), typst, |_| {
                format!("[{title}]")
            }),
            None => typst.to_owned(),
        };
        let output_masked = mask_typst(&shown);
        let source_parts = cut(
            &source_masked,
            body,
            if self.report {
                re!(r"\\chapter\*?\s*[\[{]")
            } else {
                re!(r"\\section\*?\s*[\[{]")
            },
        );
        let output_parts = cut(
            &output_masked,
            &shown,
            re!(r"(?m)^(?:= |#heading\((?!level: [2-9]))"),
        );
        let lowest_section = (source_parts.len() == output_parts.len()).then(|| {
            source_parts
                .iter()
                .zip(&output_parts)
                .map(|(source, output)| coverage(&words_of(source), &words_of(output)))
                .fold(f64::INFINITY, f64::min)
        });
        let (source, output) = (words_of(&source_masked), words_of(&output_masked));
        WordCheck {
            coverage: coverage(&source, &output),
            lowest_section,
            lost: lost_words(&source, &output),
        }
    }

    /// The checks on the project in staging; files: each converted file's path and Typst, the
    /// main one first.
    pub(crate) async fn check(
        &self,
        staging: &Path,
        files: &[(String, String)],
        options: &ConvertOptions,
    ) -> Checks {
        let compiled = compile_scratch(options, staging, &self.out, options.engine, &[]).await;
        let diagnostics: Vec<CheckMessage> = compiled
            .diagnostics
            .iter()
            .map(|(severity, message, file, line)| CheckMessage {
                severity: severity.clone(),
                message: message.split('\n').next().unwrap_or("").to_owned(),
                file: file.clone(),
                line: *line,
            })
            .collect();
        let typst = typst_whole(files);
        let code = without_raw(&typst);
        let mut label_names: Vec<String> = Vec::new();
        for m in all(re!(r"(?<![(\w])<([A-Za-z0-9_:.-]+)>"), &code) {
            if !label_names.iter().any(|l| l == g(&m, 1)) {
                label_names.push(g(&m, 1).to_owned());
            }
        }
        let found = if compiled.ok {
            typst_query(options, staging, &self.out, &label_names).await
        } else {
            None
        };
        let source_labels: Vec<String> = self.labels.iter().map(|l| typst_label(l)).collect();
        let missing: Vec<String> = source_labels
            .iter()
            .filter(|label| match &found {
                Some(found) => !found
                    .labels
                    .iter()
                    .any(|(name, n)| name == *label && *n > 0),
                None => !label_names.contains(label),
            })
            .cloned()
            .collect();

        // references and citations: each use in the source against each in the output
        let refs_in: Vec<String> = all(
            re!(r"\\(?:[cC]ref|ref|eqref|autoref|pageref|vref|nameref|labelcref)\*?\s*\{([^}]*)\}"),
            &self.whole,
        )
        .iter()
        .flat_map(|m| g(m, 1).split(',').map(typst_label).collect::<Vec<_>>())
        .filter(|target| !target.is_empty())
        .collect();
        let uses: Vec<String> = all(
            re!(r"(?<![\p{L}\p{N}\\])@([A-Za-z0-9_:.-]*[A-Za-z0-9_-])|#ref\(<([^>]+)>"),
            &code,
        )
        .iter()
        .map(|m| opt(m, 1).unwrap_or_else(|| g(m, 2)).to_owned())
        .collect();
        let cited = |key: &String| self.bib_keys.contains(key);
        let refs_out: Vec<String> = uses.iter().filter(|r| !cited(r)).cloned().collect();
        let cites_in: Vec<String> = all(
            re!(r"\\(?:[A-Za-z]*cite[A-Za-z]*|nocite)\*?((?:\s*\[[^\]]*\])*)\s*\{([^}]*)\}"),
            &self.whole,
        )
        .iter()
        .flat_map(|m| {
            g(m, 2)
                .split(',')
                .map(|k| crate::js::trim(k).to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|key| !key.is_empty() && key != "*")
        .collect();
        let mut cites_out: Vec<String> = uses.iter().filter(|r| cited(r)).cloned().collect();
        cites_out.extend(
            all(re!(r#"#cite\((?:<([^>]+)>|label\("([^"]+)"\))"#), &typst)
                .iter()
                .map(|m| opt(m, 1).unwrap_or_else(|| g(m, 2)).to_owned()),
        );

        let floats_in = latex_floats(&self.whole, &self.theorems);
        let kinds = tally(found.as_ref().map_or(&[][..], |f| f.figures.as_slice()));
        let kind = |name: &str| kinds.iter().find(|(k, _)| k == name).map_or(0, |(_, n)| *n);
        let floats: BTreeMap<String, Count> = FLOAT_KINDS
            .iter()
            .map(|float| {
                let output = match *float {
                    "figure" => "image",
                    "listing" => "raw",
                    other => other,
                };
                let count = Count {
                    source: Some(floats_in.get(*float).copied().unwrap_or(0)),
                    output: found.as_ref().map(|_| kind(output)),
                };
                ((*float).to_owned(), count)
            })
            .collect();
        let equations = Count {
            source: Some(numbered_equations(&self.whole)),
            output: found.as_ref().map(|f| f.equations),
        };
        let mut result = Checks {
            compiles: compiled.ok && !diagnostics.iter().any(|d| d.severity == "error"),
            diagnostics,
            labels: LabelCheck {
                source: source_labels.len(),
                kept: source_labels.len() - missing.len(),
                missing,
            },
            references: use_check(&refs_in, &refs_out, false),
            citations: use_check(&cites_in, &cites_out, true),
            equations,
            floats,
            words: self.words(&typst),
            undefined_references: None,
            ok: false,
        };
        result.ok = result.compiles
            && result.labels.missing.is_empty()
            && result.words.lost.is_empty()
            && result.references.kept == result.references.source
            && result.citations.kept == result.citations.source
            && result.citations.invented.as_ref().is_none_or(Vec::is_empty)
            && equations.output == equations.source
            && result.floats.values().all(|f| f.output == f.source);
        result
    }
}
