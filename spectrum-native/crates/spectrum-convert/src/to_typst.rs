//! LaTeX to Typst for documents written to the house LaTeX style, as the conversion design has it
//! (2.8's `services/convert/toTypst.js`). A pre-pass holds every house construct (floats,
//! pictures, listings, pseudocode, theorems, units, the title block) as a token; pandoc reads the
//! prose and the text of each held piece in one run; a pass over pandoc's JSON writes references,
//! citations, maths and headings; then the house writers put the constructs back. Pure: the caller
//! runs pandoc and the picture compiles (`service::latex_to_typst`).

mod assemble;
mod ast;
mod blocks;
mod chemistry;
mod context;
mod counterparts;
mod facts;
mod inline;
mod maths;
mod preamble;
mod prepare;
pub(crate) mod re;
mod regions;
mod render;
mod state;
mod tables;
#[cfg(test)]
mod tests;

pub(crate) use assemble::assemble_typst;
pub(crate) use ast::ast_to_typst;
pub(crate) use context::{Ctx, Drawn, Picture, QueueItem, typ_path};
pub(crate) use counterparts::counterparts;
pub(crate) use facts::{Facts, latex_facts};
pub(crate) use preamble::{picture_document, typst_definitions, typst_preamble};
pub(crate) use prepare::prepare_latex;
pub(crate) use regions::mark_latex_input;
pub(crate) use state::State;

use std::collections::BTreeSet;

use typst_syntax::is_id_continue;

use crate::js::{fixed, number, trim};
use crate::service::unknown::xcolor;
use facts::Colour;
use re::{exec, g, opt, re, test, utf16_len};

pub(crate) const TODAY: &str =
    "#datetime.today().display(\"[day padding:none] [month repr:long] [year]\")";

/// LaTeX's font sizes in an 11 pt document, the house size, rounded as the title page rule card
/// has them, in 2.8's order.
pub(crate) const SIZES: [(&str, u32); 10] = [
    ("tiny", 6),
    ("scriptsize", 8),
    ("footnotesize", 9),
    ("small", 10),
    ("normalsize", 0),
    ("large", 12),
    ("Large", 14),
    ("LARGE", 17),
    ("huge", 21),
    ("Huge", 25),
];
/// The size switches as a pattern's alternatives.
pub(crate) const SIZE_NAMES: &str =
    "tiny|scriptsize|footnotesize|small|normalsize|large|Large|LARGE|huge|Huge";

/// A size switch's points; 0 for `\normalsize`.
pub(crate) fn size_of(name: &str) -> Option<u32> {
    SIZES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Text Typst gives a look of its own: `\fbox{Reset}` framed, soul's `\so{FRAGILE}` spaced out,
/// `\caps{Note}` in small capitals: each command's arguments and what opens its Typst.
pub(crate) const LOOKS: [(&str, &str, &str); 6] = [
    (
        "fbox",
        "m",
        "#box(stroke: 0.4pt, inset: (x: 3pt), outset: (y: 3pt))[",
    ),
    (
        "framebox",
        "oom",
        "#box(stroke: 0.4pt, inset: (x: 3pt), outset: (y: 3pt))[",
    ),
    ("so", "m", "#text(tracking: 0.25em)["),
    ("textls", "om", "#text(tracking: 0.1em)["),
    ("caps", "m", "#smallcaps["),
    ("xout", "m", "#strike["),
];

/// The commands whose argument the converter keeps as text itself, which the word check counts as
/// the LaTeX's words.
pub(crate) const TEXT_COMMANDS: [&str; 7] =
    ["fbox", "framebox", "so", "textls", "caps", "xout", "ce"];

/// The names typed before a reference, `Figure~\ref{fig:x}`, which Typst prints itself.
pub(crate) const REFERENCE_NAMES: &str = r"\b(?:Figures?|Fig\.|Tables?|Sections?|Chapters?|Equations?|Eqs?\.|Listings?|Algorithms?|Appendix|Theorems?|Lemmas?|Definitions?|Examples?)";

/// A LaTeX label with only what a Typst one takes: letters and digits of any script, _ : . and -.
fn plain_label(name: &str) -> String {
    let mut out: String = trim(name)
        .chars()
        .map(|c| {
            if is_id_continue(c) || matches!(c, ':' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    if out.starts_with([':', '.']) {
        out.insert(0, '-');
    }
    out
}

/// The document's labels by the name each has in Typst, no two the same: one whose name had to
/// change into another's, or into a source's key, takes a number.
#[derive(Debug, Clone, Default)]
pub(crate) struct Labels(Vec<(String, String)>);

impl Labels {
    pub(crate) fn new(labels: &[String], keys: &BTreeSet<String>) -> Self {
        let mut names: Vec<(usize, String)> = Vec::new();
        let mut taken = keys.clone();
        // a name that stays as it is comes first
        let (same, changed): (Vec<_>, Vec<_>) = labels
            .iter()
            .enumerate()
            .partition(|(_, l)| plain_label(l) == **l);
        for (place, label) in same.into_iter().chain(changed) {
            let plain = plain_label(label);
            let name = std::iter::once(plain.clone())
                .chain((2..=taken.len() + 2).map(|n| format!("{plain}-{n}")))
                .find(|name| !taken.contains(name))
                .unwrap_or(plain);
            taken.insert(name.clone());
            names.push((place, name));
        }
        names.sort_unstable();
        let names = names.into_iter().map(|(_, name)| name);
        Self(labels.iter().cloned().zip(names).collect())
    }

    pub(crate) fn has(&self, label: &str) -> bool {
        self.0.iter().any(|(l, _)| l == label)
    }

    /// A label's name in Typst.
    pub(crate) fn typst(&self, label: &str) -> String {
        let label = trim(label);
        self.0
            .iter()
            .find(|(l, _)| l == label)
            .map_or_else(|| plain_label(label), |(_, name)| name.clone())
    }

    /// Every label's name in Typst.
    pub(crate) fn names(&self) -> Vec<String> {
        self.0.iter().map(|(_, name)| name.clone()).collect()
    }
}

/// A label that is there: 2.8 took an empty one for none.
pub(crate) fn some_label(label: Option<String>) -> Option<String> {
    label.filter(|l| !l.is_empty())
}

const PAD: usize = 48;

/// A preamble line with its comment in column 49, or one space after a line too long for that.
pub(crate) fn commented(code: &str, comment: &str) -> String {
    let length = utf16_len(code);
    if length < PAD {
        format!("{code}{}// {comment}", " ".repeat(PAD - length))
    } else {
        format!("{code} // {comment}")
    }
}

/// An xcolor colour as Typst: a name (xcolor's or one the document defines), a mix with white or
/// black (red!20, blue!50!black), or a value in a model (`[rgb]{0.2,0.4,0.6}`, `[RGB]`, `[HTML]`,
/// `[gray]`); None for any other.
pub(crate) fn typst_colour(
    colour: &str,
    model: Option<&str>,
    defined: &[(String, Colour)],
) -> Option<String> {
    let value = trim(colour);
    let parts: Vec<&str> = value.split(',').map(trim).collect();
    let pct = |n: &str| format!("{}%", fixed(re::number(n) * 100.0, 1));
    let decimal = re!(r"^\d*\.?\d+$");
    match trim(model.unwrap_or("")) {
        "" => {}
        "rgb" => {
            return (parts.len() == 3 && parts.iter().all(|p| test(decimal, p))).then(|| {
                let each: Vec<String> = parts.iter().map(|p| pct(p)).collect();
                format!("rgb({})", each.join(", "))
            });
        }
        "RGB" => {
            return (parts.len() == 3 && parts.iter().all(|p| test(re!(r"^\d+$"), p)))
                .then(|| format!("rgb({})", parts.join(", ")));
        }
        "HTML" => {
            return test(re!(r"^[0-9A-Fa-f]{6}$"), value)
                .then(|| format!("rgb(\"#{}\")", value.to_lowercase()));
        }
        "gray" => return test(decimal, value).then(|| format!("luma({})", pct(value))),
        _ => return None,
    }
    let mix = exec(
        re!(r"^([A-Za-z]+)(?:!(\d+(?:\.\d+)?)(?:!(white|black))?)?$"),
        value,
    )?;
    let name = g(&mix, 1);
    let base = xcolor(name).map(str::to_owned).or_else(|| {
        // a later \definecolor of a name is the one that counts
        let own = defined.iter().rev().find(|(n, _)| n == name)?;
        typst_colour(&own.1.spec, Some(&own.1.model), &[])
    })?;
    let Some(share) = opt(&mix, 2) else {
        return Some(base);
    };
    let rest = 100.0 - re::number(share);
    Some(if rest <= 0.0 {
        base
    } else {
        let mixer = if opt(&mix, 3) == Some("black") {
            ".darken("
        } else {
            ".lighten("
        };
        format!("{base}{mixer}{}%)", number(rest))
    })
}

/// Where each use of `\name` in text starts and where its name ends: one not followed by a letter
/// (or by a star, when star is false).
pub(crate) fn command_uses(text: &str, name: &str, star: bool) -> Vec<(usize, usize)> {
    let needle = format!("\\{name}");
    text.match_indices(&needle)
        .map(|(at, _)| (at, at + needle.len()))
        .filter(|&(_, end)| {
            !text
                .as_bytes()
                .get(end)
                .is_some_and(|b| b.is_ascii_alphabetic() || (!star && *b == b'*'))
        })
        .collect()
}
