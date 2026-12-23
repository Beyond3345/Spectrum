//! Checks 2 to 6 of an answer (2.8's `checkReplacement`): the words and numbers, labels, references and
//! citations, maths, pictures, web addresses, code and settings of the region stay as they were, the formatting
//! too, nothing is newly hidden, and the answer is about as long.

use std::sync::LazyLock;

use regex::Regex;

use super::formats::{check_formats, count_of, counts, latex_words, source_prose, typst_words};
use crate::js::{captures, fancy, regex};
use crate::latex_read::{literals, mask_comments, math_spans};

/// What the checks compare in a region.
struct Facts {
    words: Vec<String>,
    labels: Vec<String>,
    refs: Vec<String>,
    maths: Vec<String>,
    /// What is typed as it is: each picture's file, web address and piece of code.
    typed: Vec<String>,
    /// How many commands keep their text off the page.
    hidden: usize,
    settings: Vec<String>,
}

static RAW: LazyLock<Regex> = LazyLock::new(|| regex(r"```[\s\S]*?```|`[^`\n]*`"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"(^|[^:\\])//[^\n]*"));
static BLOCK_COMMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"/\*[\s\S]*?\*/"));
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    regex(r#"(?:https?://|mailto:|www\.)[^\s"'<>()\[\]{}]*[^\s"'<>()\[\]{}.,;:!?]"#)
});
static TYPST_IMAGE: LazyLock<Regex> = LazyLock::new(|| regex(r#"\bimage\(\s*"([^"\n]*)""#));
static TYPST_HIDDEN: LazyLock<Regex> = LazyLock::new(|| regex(r"\bhide\s*[(\[]"));
static LATEX_TYPED: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\\include(?:graphics|svg|pdf)\*?\s*(?:\[[^\]]*\])?\s*\{([^}]*)\}|\\texttt\s*\{([^{}]*)\}",
    )
});
// a conditional, a box that is set and never printed, and space the size of some text
static LATEX_HIDDEN: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\\(?:if[A-Za-z]*|setbox|sbox|savebox|[hv]?phantom)\b"));
static LATEX_TABLE: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\\begin\{(?:tabular|longtable|tabu|array)[\s\S]*\\end\{(?:tabular|longtable|tabu|array)[a-z*]*\}",
    )
});
static IMPORT_PATH: LazyLock<Regex> = LazyLock::new(|| regex(r#"#(?:import|include)\s+"[^"\n]*""#));
static ESCAPED: LazyLock<Regex> = LazyLock::new(|| regex(r"\\[\\$@<]"));
static TYPST_MATHS: LazyLock<Regex> = LazyLock::new(|| regex(r"\$(?:[^$\\]|\\.)*\$"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| regex(r"\s+"));
static TYPST_LABEL: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| fancy(r"(?<![(A-Za-z0-9_])<([\p{L}\p{N}_:.-]+)>"));
static TYPST_REF: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy(r"(?<![\p{L}\p{N}\\])@([\p{L}\p{N}_:.-]*[\p{L}\p{N}_-])|\(<([\p{L}\p{N}_:.-]+)>")
});
static TYPST_SETTING: LazyLock<Regex> =
    LazyLock::new(|| regex(r"#\s*(?:import|include|set|show)\b[^\n]*"));
static LATEX_LABEL: LazyLock<Regex> = LazyLock::new(|| regex(r"\\label\s*\{([^}]*)\}"));
static LATEX_REF: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\\(?:[cC]ref|ref|eqref|autoref|pageref|vref|nameref|labelcref|[A-Za-z]*cite[A-Za-z]*|nocite)\*?(?:\s*\[[^\]]*\])*\s*\{([^}]*)\}",
    )
});
static LATEX_SETTING: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy(
        r"\\(?:usepackage|RequirePackage|documentclass|(?:re)?newcommand|providecommand|def|(?:re)?newenvironment|DeclareMathOperator|geometry|hypersetup|pagestyle|setmainfont|setsansfont|usetikzlibrary|sisetup|input|include|makeatletter)(?![A-Za-z])[^\n]*|\\(?:begin|end)\s*\{document\}",
    )
});

fn typst_facts(text: &str) -> Facts {
    // comments and raw text, and the path of an #import or #include, where nothing is a label or reference
    let bare = RAW.replace_all(text, " ");
    let bare = BLOCK_COMMENT.replace_all(&bare, " ");
    let bare = COMMENT.replace_all(&bare, "$1").into_owned();
    let code = IMPORT_PATH.replace_all(&bare, " ");
    let code = ESCAPED.replace_all(&code, " ");
    let maths = TYPST_MATHS
        .find_iter(&code)
        .map(|m| SPACES.replace_all(m.as_str(), " ").into_owned())
        .collect();
    let prose = TYPST_MATHS.replace_all(&code, " ");
    Facts {
        words: typst_words(text).into_iter().map(|(w, _)| w).collect(),
        labels: captures(&TYPST_LABEL, &prose)
            .filter_map(|c| c.get(1).map(|m| m.as_str().to_owned()))
            .collect(),
        refs: captures(&TYPST_REF, &prose)
            .filter_map(|c| c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_owned()))
            .collect(),
        maths,
        typed: RAW
            .find_iter(text)
            .chain(ADDRESS.find_iter(&bare))
            .map(|m| SPACES.replace_all(m.as_str(), " ").into_owned())
            .chain(TYPST_IMAGE.captures_iter(&bare).map(|c| c[1].to_owned()))
            .collect(),
        hidden: TYPST_HIDDEN.find_iter(&bare).count(),
        settings: TYPST_SETTING
            .find_iter(&bare)
            .map(|m| m.as_str().trim().to_owned())
            .collect(),
    }
}

fn latex_facts(text: &str) -> Facts {
    let code = mask_comments(text);
    Facts {
        words: latex_words(&code).into_iter().map(|(w, _)| w).collect(),
        labels: LATEX_LABEL
            .captures_iter(&code)
            .map(|c| c[1].trim().to_owned())
            .collect(),
        refs: LATEX_REF
            .captures_iter(&code)
            .flat_map(|c| {
                c[1].split(',')
                    .map(|k| k.trim().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect(),
        maths: math_spans(&code)
            .into_iter()
            .map(|(s, e)| {
                SPACES
                    .replace_all(code.get(s..e).unwrap_or_default(), " ")
                    .into_owned()
            })
            .collect(),
        typed: literals(&code)
            .into_iter()
            .map(|(s, e)| SPACES.replace_all(&code[s..e], " ").into_owned())
            .chain(
                LATEX_TYPED.captures_iter(&code).filter_map(|c| {
                    Some(c.get(1).or_else(|| c.get(2))?.as_str().trim().to_owned())
                }),
            )
            .collect(),
        hidden: LATEX_HIDDEN.find_iter(&code).count(),
        settings: captures(&LATEX_SETTING, &code)
            .filter_map(|c| c.get(0).map(|m| m.as_str().trim().to_owned()))
            .collect(),
    }
}

fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}

/// Checks 2 to 6 of a replacement (`after`) for the region's converted text (`before`), whose source is
/// `original`: the fault, one sentence for the model, or `None`. `latex`: the region is LaTeX.
pub(crate) fn check_replacement(
    before: &str,
    after: &str,
    latex: bool,
    original: &str,
    kind: Option<&str>,
) -> Option<String> {
    let facts = if latex { latex_facts } else { typst_facts };
    let (a, b) = (facts(before), facts(after));
    // a table's cells stay in the order they had (its caption may move)
    let cells = if kind == Some("table-layout") {
        let table = LATEX_TABLE.find(before).filter(|_| latex);
        let mut rest = b.words.iter();
        facts(table.map_or(before, |m| m.as_str()))
            .words
            .iter()
            .all(|w| rest.any(|x| x == w))
    } else {
        true
    };
    // every word kept, in any order (a CV header's two sides come one after the other in LaTeX, side by side
    // as converted); a word added only where the original has it, as the converter loses some (\fbox{Reset})
    let had = counts(a.words);
    let has = counts(b.words);
    let source = counts(
        source_prose(original, !latex)
            .into_iter()
            .map(|(w, _)| w)
            .collect(),
    );
    if had.iter().any(|(w, n)| count_of(&has, w) < *n)
        || has
            .iter()
            .any(|(w, n)| *n > count_of(&had, w).max(count_of(&source, w)))
    {
        return Some(
            "The words changed. Keep every word and number of the region, and add none that the ORIGINAL does not have."
                .into(),
        );
    }
    if !cells {
        return Some("The table's cells changed places. Keep every cell, in order.".into());
    }
    if sorted(a.labels) != sorted(b.labels) {
        return Some("The labels changed. Keep every label exactly as it was.".into());
    }
    if sorted(a.refs) != sorted(b.refs) {
        return Some(
            "A reference or citation was added or removed. Keep every one exactly as it was."
                .into(),
        );
    }
    if sorted(a.maths) != sorted(b.maths) {
        return Some("The maths changed. Keep every piece of maths exactly as it was.".into());
    }
    if sorted(a.typed) != sorted(b.typed) {
        return Some(
            "A picture, web address or piece of code changed. Keep every one exactly as it was."
                .into(),
        );
    }
    if b.hidden > a.hidden {
        return Some(if latex {
            "Text was hidden. Do not add \\phantom, \\iffalse or any other \\if, or a box that is not printed.".into()
        } else {
            "Text was hidden. Do not add #hide.".into()
        });
    }
    // only what the region already had, such as a long table's #show rule
    let mut settings = a.settings;
    let added = b
        .settings
        .iter()
        .any(|s| match settings.iter().position(|x| x == s) {
            Some(at) => {
                settings.remove(at);
                false
            }
            None => true,
        });
    if added {
        return Some(if latex {
            "Do not add \\usepackage or any other preamble command.".into()
        } else {
            "Do not add #import, #include, #set page, #set text, #set document or any #set or #show rule.".into()
        });
    }
    if let Some(fault) = check_formats(before, after, latex, original, kind) {
        return Some(fault);
    }
    if after.chars().count() > 3 * before.chars().count() + 200 {
        return Some("The answer is too long. Keep it about as long as the region.".into());
    }
    None
}
