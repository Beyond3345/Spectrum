//! The checks of the conversion design's section 6.2 for a Typst to LaTeX conversion: the LaTeX
//! compiles with the user's engine, and the labels, references, citations, numbered equations,
//! floats and words of the Typst (as Typst itself counts them) came through.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::{Captures, Regex};
use spectrum_compile::LatexEngine;

use crate::js::trim;
use crate::latex_read::environments;
use crate::service::checks::{
    CheckMessage, Checks, Count, FLOAT_KINDS, LabelCheck, WordCheck, cited_keys, cited_pages,
    coverage, last_pass, latex_floats, latex_prose, lost_words, mask_typst, numbered_equations,
    use_check, words_of,
};
use crate::service::compile::{Compiled, ConvertOptions, compile_scratch, typst_query};
use crate::to_latex::{re, typst_algorithms, typst_prose};
use crate::typst_read::Uses;

/// One file of the document, for the checks: its Typst and what it uses, and where its LaTeX is.
#[derive(Debug, Clone)]
pub(super) struct CheckFile {
    pub out: String,
    pub text: String,
    pub uses: Uses,
}

/// What a conversion's checks were made from, to make them again on the converted project in
/// another folder (after the AI model tidied it, or the user edited it).
#[derive(Debug, Clone)]
pub(crate) struct Recheck {
    pub(super) root: PathBuf,
    pub(super) doc: String,
    /// The converted main file.
    pub(super) out: String,
    /// The document's files, the main one first.
    pub(super) files: Vec<CheckFile>,
    pub(super) labels: Vec<String>,
    /// The names the document gives its theorem-like environments.
    pub(super) theorems: Vec<String>,
    /// What Typst drew into the pictures, whose words the LaTeX has there.
    pub(super) drawn: Vec<String>,
}

/// What the LaTeX compile said: each error of its log, that no PDF came of it, and the warnings
/// about references, citations and labels still there after its last pass (log).
fn compile_messages(compiled: &Compiled, log: &str) -> Vec<CheckMessage> {
    let message = |severity: &str, message: &str, line| CheckMessage {
        severity: severity.to_owned(),
        message: trim(message).to_owned(),
        file: None,
        line,
    };
    let mut out: Vec<CheckMessage> = ERROR_LINE
        .captures_iter(&compiled.log)
        .map(|m| {
            let text = m.get(2).or(m.get(3)).map_or("", |g| g.as_str());
            message(
                "error",
                text,
                m.get(1).and_then(|l| l.as_str().parse().ok()),
            )
        })
        .collect();
    if !compiled.ok {
        out.push(CheckMessage {
            severity: "error".to_owned(),
            message: compiled
                .error
                .clone()
                .unwrap_or_else(|| "No PDF was produced.".to_owned()),
            file: None,
            line: None,
        });
    }
    out.extend(
        WARNING
            .captures_iter(log)
            .map(|m| message("warning", &m[1], None)),
    );
    out
}

impl Recheck {
    /// The checks again, on the converted project in dir.
    pub(crate) async fn run(&self, dir: &Path, options: &ConvertOptions) -> Checks {
        let latex: Vec<String> = self
            .files
            .iter()
            .map(|f| crate::tex::read_rel(dir, &f.out).unwrap_or_default())
            .collect();
        self.check(dir, &latex, options).await
    }

    /// The checks on the converted project in staging; latex: each file's LaTeX, in order.
    pub(super) async fn check(
        &self,
        staging: &Path,
        latex: &[String],
        options: &ConvertOptions,
    ) -> Checks {
        // pdfLaTeX can't write Chinese, whatever the settings ask for
        let main = crate::tex::read_rel(staging, &self.out).unwrap_or_default();
        let engine = if options.engine == LatexEngine::PdfLatex && main.contains("{ctex}") {
            LatexEngine::Auto
        } else {
            options.engine
        };
        let compiled = compile_scratch(options, staging, &self.out, engine, &[]).await;
        let log = last_pass(&compiled.log);
        let diagnostics = compile_messages(&compiled, log);
        let latex = latex.join("\n");
        let output_labels: Vec<&str> = LABEL
            .captures_iter(&latex)
            .filter_map(|m| m.get(1).or(m.get(2)).map(|g| g.as_str()))
            .collect();
        let missing: Vec<String> = self
            .labels
            .iter()
            .filter(|l| !output_labels.contains(&l.as_str()))
            .cloned()
            .collect();
        // what Typst's parser finds in the source: each @ reference, #ref and #cite, outside raw
        // text and code
        let is_label = |name: &&String| self.labels.contains(name);
        let at = || self.files.iter().flat_map(|f| &f.uses.at);
        let refs_in: Vec<String> = at()
            .filter(is_label)
            .chain(self.files.iter().flat_map(|f| &f.uses.refs))
            .cloned()
            .collect();
        let cites_in: Vec<String> = at()
            .filter(|name| !is_label(name))
            .chain(self.files.iter().flat_map(|f| &f.uses.cites))
            .cloned()
            .collect();
        let refs_out: Vec<String> = REFS
            .captures_iter(&latex)
            .flat_map(|m| {
                m[1].split(',')
                    .map(|t| trim(t).to_owned())
                    .collect::<Vec<_>>()
            })
            .collect();
        let cites_out = cited_keys(&latex);
        // what Typst itself counts in the original: numbered equations and figures by kind
        let found = typst_query(options, &self.root, &self.doc, &[]).await;
        let floats_out = latex_floats(&latex, &self.theorems);
        let floats = FLOAT_KINDS
            .iter()
            .map(|kind| {
                let typst_kind = match *kind {
                    "figure" => "image",
                    "listing" => "raw",
                    other => other,
                };
                let source = found
                    .as_ref()
                    .map(|f| f.figures.iter().filter(|k| *k == typst_kind).count());
                let count = Count {
                    source,
                    output: floats_out.get(*kind).copied(),
                };
                ((*kind).to_owned(), count)
            })
            .collect();
        let equations = Count {
            source: found.as_ref().map(|f| f.equations),
            output: Some(numbered_equations(&latex)),
        };
        let words = self.words(&latex);
        let undefined = UNDEFINED.is_match(log);
        let mut result = Checks {
            compiles: compiled.ok && !diagnostics.iter().any(|d| d.severity == "error"),
            diagnostics,
            labels: LabelCheck {
                source: self.labels.len(),
                kept: self.labels.len() - missing.len(),
                missing,
            },
            references: use_check(&refs_in, &refs_out, false),
            citations: use_check(&cites_in, &cites_out, true),
            equations,
            floats,
            words,
            undefined_references: Some(undefined),
            ok: false,
        };
        result.ok = result.compiles
            && !undefined
            && result.labels.missing.is_empty()
            && result.words.lost.is_empty()
            && result.references.kept == result.references.source
            && result.citations.kept == result.citations.source
            && result.citations.invented.as_ref().is_none_or(Vec::is_empty)
            && result.equations.output == result.equations.source
            && result.floats.values().all(|f| f.output == f.source);
        result
    }

    /// The share of the Typst's words the LaTeX has. What each side prints of itself, or keeps
    /// in an argument the masks leave out, is set level first: the and of `\cref{a,b}`, a
    /// theorem's title, a listing's caption, a link's text, a citation's page; the Typst's units and its outline's
    /// titles.
    fn words(&self, latex: &str) -> WordCheck {
        let out =
            LISTING_CAPTION.replace_all(latex, |m: &Captures<'_>| format!(" {} {}", &m[2], &m[1]));
        let out = CREF.replace_all(&out, |m: &Captures<'_>| {
            let ands = vec!["and"; m[1].split(',').count() - 1];
            format!(" {} ", ands.join(" "))
        });
        let out = TITLED_ENV.replace_all(&out, |m: &Captures<'_>| {
            if FLOAT_ENVS.iter().any(|env| m[1].starts_with(env)) {
                m[0].to_owned()
            } else {
                format!(" {} ", &m[2])
            }
        });
        let out = CAPTION.replace_all(&out, |m: &Captures<'_>| format!(" {} ", &m[1]));
        let out = NOLINKURL.replace_all(&out, |m: &Captures<'_>| format!(" {} ", &m[1]));
        let out = format!("{out}{}", cited_pages(latex));
        let typst: Vec<String> = self.files.iter().map(|f| typst_prose(&f.text)).collect();
        let typst = typst.join("\n");
        let typst = OUTLINE.replace_all(&typst, " ");
        let typst = UNIT.replace_all(&typst, |m: &Captures<'_>| m[1].to_owned());
        let mut before = words_of(&mask_typst(&typst));
        let mut after = words_of(&latex_prose(&out, &TEXT_COMMANDS.map(str::to_owned)));
        for drawn in &self.drawn {
            after.extend(words_of(&mask_typst(&typst_prose(drawn))));
        }
        // pseudocode, but for the keywords, which are commands in LaTeX
        let keyword = |word: &String| ALGORITHM_WORDS.contains(&word.to_lowercase().as_str());
        for algorithm in self.files.iter().flat_map(|f| typst_algorithms(&f.text)) {
            before.extend(words_of(&mask_typst(&algorithm)));
        }
        for algorithm in environments(latex, &["algorithmic"]) {
            let said = ALGORITHM_COMMAND.replace_all(&algorithm.body, " ");
            after.extend(words_of(&latex_prose(
                &said,
                &TEXT_COMMANDS.map(str::to_owned),
            )));
        }
        before.retain(|w| !keyword(w));
        after.retain(|w| !keyword(w));
        WordCheck {
            coverage: coverage(&before, &after),
            lowest_section: None,
            lost: lost_words(&before, &after),
        }
    }
}

static ALGORITHM_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\\(?:State|If|ElsIf|Else|While|ForAll|For|Repeat|Until|Loop|Function|Procedure|Require|Ensure|Return|Comment|Call|End[A-Z][a-z]+)\b",
    )
});
const ALGORITHM_WORDS: [&str; 19] = [
    "if",
    "else",
    "then",
    "while",
    "do",
    "for",
    "all",
    "each",
    "repeat",
    "until",
    "loop",
    "function",
    "procedure",
    "return",
    "end",
    "input",
    "output",
    "require",
    "ensure",
];
// the commands whose argument the converter keeps as text itself (2.8's TEXT_COMMANDS), and
// pandoc's #underline, #strike, #highlight, #hide, #sub and #super
const TEXT_COMMANDS: [&str; 13] = [
    "fbox",
    "framebox",
    "so",
    "textls",
    "caps",
    "xout",
    "ce",
    "ul",
    "st",
    "hl",
    "phantom",
    "textsubscript",
    "textsuperscript",
];
// the environments whose [option] is a placement or settings, not a title
const FLOAT_ENVS: [&str; 8] = [
    "figure",
    "table",
    "algorithm",
    "subfigure",
    "minipage",
    "lstlisting",
    "tabular",
    "threeparttable",
];

static ERROR_LINE: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^(?:\./)?[^\s:]+\.tex:(\d+): (.*)$|^! (.*)$"));
static WARNING: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?:LaTeX|Package \w+) Warning: ((?:Reference|Citation|Label)[^\n]*)"));
static LABEL: LazyLock<Regex> = LazyLock::new(|| re(r"\\label\{([^}]+)\}|\blabel=\{([^}]+)\}"));
static REFS: LazyLock<Regex> =
    LazyLock::new(|| re(r"\\(?:[cC]ref|ref|eqref|autoref|pageref)\*?\{([^}]*)\}"));
static UNDEFINED: LazyLock<Regex> = LazyLock::new(|| {
    re(r"There were undefined references|Reference `[^']+' on page \d+ undefined")
});
static LISTING_CAPTION: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(\\begin\{lstlisting\}\[(?:[^\]{]|\{[^{}]*\})*?)caption=\{((?:[^{}]|\{[^{}]*\})*)\}")
});
static CREF: LazyLock<Regex> = LazyLock::new(|| re(r"\\[cC]ref\{([^}]*)\}"));
static TITLED_ENV: LazyLock<Regex> = LazyLock::new(|| re(r"\\begin\{(\w+)\}\[([^\]]*)\]"));
static CAPTION: LazyLock<Regex> = LazyLock::new(|| re(r"caption=\{((?:[^{}]|\{[^{}]*\})*)\}"));
static NOLINKURL: LazyLock<Regex> = LazyLock::new(|| re(r"\\nolinkurl\{([^}]*)\}"));
static OUTLINE: LazyLock<Regex> = LazyLock::new(|| re(r"#outline\([^)]*\)"));
static UNIT: LazyLock<Regex> = LazyLock::new(|| re(r"(\d)~[^\s,;:!?)\]]+"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_check_sets_both_sides_level() {
        let check = Recheck {
            root: PathBuf::new(),
            doc: "main.typ".to_owned(),
            out: "main.tex".to_owned(),
            files: vec![CheckFile {
                out: "main.tex".to_owned(),
                text: "#set text(lang: \"en\")\n= Results\nSee @fig:a and @fig:b for 4.7~kΩ, as the #strong[theorem] of Euclid says. // not this"
                    .to_owned(),
                uses: Uses::default(),
            }],
            labels: Vec::new(),
            theorems: Vec::new(),
            drawn: Vec::new(),
        };
        let words = check.words(
            "\\section{Results}\nSee \\cref{fig:a,fig:b} for \\qty{4.7}{\\kilo\\ohm}, as the \\textbf{theorem} of Euclid says.\n\\begin{figure}[ht]\\end{figure}",
        );
        assert_eq!(words.lost, Vec::<String>::new());
        assert!((words.coverage - 1.0).abs() < f64::EPSILON);
        let lost = check.words("\\section{Results}\nSee for, as the of Euclid says.");
        assert_eq!(lost.lost, ["and", "theorem"]);
    }
}
