//! The Citation Standard switcher (Blueprint 6B, `style_switch.rs`): a standard (APA 7 by default; Harvard,
//! IEEE, Chicago, MLA, Vancouver, Nature, ACS, Springer/LNCS) written into the main document's bibliography
//! setup, and the previous standard's code taken out. LaTeX: biblatex's package options, `\addbibresource` and
//! `\printbibliography`, or natbib, `\bibliographystyle` and `\bibliography`; superseded `cite`, `apacite`,
//! `harvard`, `biblatex-chicago`, stale `\DeclareLanguageMapping`s. Typst: `#bibliography(…, style: …)`. The
//! result is the whole new text; [`one_edit`] makes it the single replacement an editor applies as one undo step.

mod latex;
mod typst;

use std::ops::Range;
use std::path::Path;

use crate::error::RefError;
use crate::project::{folder_of, normalise, safe_join};
use crate::review::document_files;
use spectrum_core::notice_fill;
use spectrum_core::notices::references::Key as K;

/// A bibliography standard the switcher writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CitationStandard {
    #[default]
    Apa7,
    Harvard,
    Ieee,
    Chicago,
    Mla,
    Vancouver,
    Nature,
    Acs,
    SpringerLncs,
}

impl CitationStandard {
    pub const ALL: [Self; 9] = [
        Self::Apa7,
        Self::Harvard,
        Self::Ieee,
        Self::Chicago,
        Self::Mla,
        Self::Vancouver,
        Self::Nature,
        Self::Acs,
        Self::SpringerLncs,
    ];

    /// As the menu names it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Apa7 => "APA 7",
            Self::Harvard => "Harvard",
            Self::Ieee => "IEEE",
            Self::Chicago => "Chicago",
            Self::Mla => "MLA",
            Self::Vancouver => "Vancouver",
            Self::Nature => "Nature",
            Self::Acs => "ACS",
            Self::SpringerLncs => "Springer/LNCS",
        }
    }

    /// biblatex's `style=` (each from TeX Live: biblatex-apa, biblatex-ieee, biblatex-chicago, biblatex-mla,
    /// biblatex-vancouver, biblatex-nature, biblatex-chem, biblatex-lncs; Harvard is biblatex's own author-year).
    pub fn biblatex_style(self) -> &'static str {
        match self {
            Self::Apa7 => "apa",
            Self::Harvard => "authoryear",
            Self::Ieee => "ieee",
            Self::Chicago => "chicago-authordate",
            Self::Mla => "mla",
            Self::Vancouver => "vancouver",
            Self::Nature => "nature",
            Self::Acs => "chem-acs",
            Self::SpringerLncs => "lncs",
        }
    }

    /// The BibTeX style natbib is paired with; MLA has none in TeX Live.
    pub fn bibtex_style(self) -> Option<&'static str> {
        Some(match self {
            Self::Apa7 => "apalike",
            Self::Harvard => "agsm",
            Self::Ieee => "IEEEtran",
            Self::Chicago => "chicago",
            Self::Mla => return None,
            Self::Vancouver => "vancouver",
            Self::Nature => "naturemag",
            Self::Acs => "achemso",
            Self::SpringerLncs => "splncs04",
        })
    }

    /// Numbered citations, as natbib's `numbers` gives them; the rest are author–year.
    pub fn numeric(self) -> bool {
        matches!(
            self,
            Self::Ieee | Self::Vancouver | Self::Nature | Self::Acs | Self::SpringerLncs
        )
    }

    /// Typst's built-in style name.
    pub fn typst_style(self) -> &'static str {
        match self {
            Self::Apa7 => "apa",
            Self::Harvard => "harvard-cite-them-right",
            Self::Ieee => "ieee",
            Self::Chicago => "chicago-author-date",
            Self::Mla => "mla",
            Self::Vancouver => "vancouver",
            Self::Nature => "nature",
            Self::Acs => "american-chemical-society",
            Self::SpringerLncs => "springer-lecture-notes-in-computer-science",
        }
    }

    fn from_biblatex(style: &str) -> Option<Self> {
        let style = style.trim();
        Self::ALL
            .into_iter()
            .find(|s| s.biblatex_style() == style)
            .or(match style {
                "ext-authoryear" | "authoryear-comp" | "authoryear-ibid" => Some(Self::Harvard),
                "chicago-notes" | "chicago-authordate-trad" => Some(Self::Chicago),
                "springer" | "lncs-numeric" => Some(Self::SpringerLncs),
                "ieee-alphabetic" => Some(Self::Ieee),
                _ => None,
            })
    }

    fn from_bibtex(style: &str) -> Option<Self> {
        let style = style.trim();
        Self::ALL
            .into_iter()
            .find(|s| s.bibtex_style() == Some(style))
            .or(match style {
                "apacite" | "apa" | "apa7" => Some(Self::Apa7),
                "harvard" | "dcu" | "kluwer" | "agsm-like" => Some(Self::Harvard),
                "ieeetr" | "IEEEtranN" | "IEEEtranS" => Some(Self::Ieee),
                "nature" => Some(Self::Nature),
                "acs" | "achemso-numeric" => Some(Self::Acs),
                "splncs" | "splncs03" | "spmpsci" => Some(Self::SpringerLncs),
                _ => None,
            })
    }

    fn from_typst(style: &str) -> Option<Self> {
        let style = style.trim().trim_end_matches(".csl");
        Self::ALL
            .into_iter()
            .find(|s| s.typst_style() == style)
            .or(match style {
                "american-psychological-association" => Some(Self::Apa7),
                "institute-of-electrical-and-electronics-engineers" => Some(Self::Ieee),
                "modern-language-association" | "modern-language-association-8" => Some(Self::Mla),
                "elsevier-harvard" => Some(Self::Harvard),
                "elsevier-vancouver" | "vancouver-superscript" => Some(Self::Vancouver),
                "chicago-notes" | "chicago-shortened-notes" => Some(Self::Chicago),
                _ => None,
            })
    }
}

/// The document's language for the switcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocLanguage {
    Latex,
    Typst,
}

impl DocLanguage {
    /// `.typ` is Typst; anything else is treated as LaTeX.
    pub fn from_path(path: &std::path::Path) -> Self {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("typ"))
        {
            Self::Typst
        } else {
            Self::Latex
        }
    }
}

/// What the document's bibliography setup is now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BibSetup {
    /// The standard its style names, when it is one of the nine.
    pub standard: Option<CitationStandard>,
    /// The style as written (`apa`, `IEEEtran`), for a style the switcher doesn't know.
    pub style: String,
    /// biblatex (`Some(true)`), BibTeX (`Some(false)`); `None` with no bibliography set up, and for Typst.
    pub biblatex: Option<bool>,
    /// The `.bib` files it names, as written.
    pub bib_files: Vec<String>,
}

/// The document's setup as it stands.
pub fn detect_setup(text: &str, language: DocLanguage) -> BibSetup {
    match language {
        DocLanguage::Latex => latex::detect(text),
        DocLanguage::Typst => typst::detect(text),
    }
}

/// The document rewritten for a standard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switched {
    pub text: String,
    /// The status line: what it is now and what was taken out.
    pub summary: String,
}

/// Rewrites the document's bibliography setup for `to`, with biblatex (Biber) or natbib and BibTeX (`biblatex`,
/// ignored for Typst), and takes out the previous standard's code. `bibs` names the project's `.bib` files for a
/// document that names none, and `outside` is [`setup_files`]: a setup made in one of them is said, never made a
/// second time. An unchanged text means it was already set up this way.
pub fn switch_standard(
    text: &str,
    language: DocLanguage,
    to: CitationStandard,
    biblatex: bool,
    bibs: &[String],
    outside: &[(String, String)],
) -> Result<Switched, RefError> {
    match language {
        DocLanguage::Typst => Ok(typst::switch(text, to, bibs)),
        DocLanguage::Latex => {
            if !biblatex && to.bibtex_style().is_none() {
                return Err(RefError::Invalid(notice_fill(
                    K::StyleNoBibtex,
                    &[("standard", &to.label())],
                )));
            }
            latex::switch(text, to, biblatex, bibs, outside)
        }
    }
}

/// The files that take part in a LaTeX document's setup, with their text: what it includes, and the classes and
/// styles of the project's own that these load. Blocking.
pub fn setup_files(root: &Path, doc: &str) -> Vec<(String, String)> {
    let doc = normalise(doc);
    let mut names = document_files(root, &doc);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut at = 0;
    while let Some(name) = names.get(at).cloned() {
        at += 1;
        let Some(text) = safe_join(root, &name).and_then(|p| std::fs::read_to_string(p).ok())
        else {
            continue;
        };
        for loaded in latex::loads(&text) {
            for folder in [folder_of(&doc), ""] {
                let file = normalise(&format!("{folder}{loaded}"));
                if safe_join(root, &file).is_some_and(|p| p.is_file()) {
                    if !names.contains(&file) {
                        names.push(file);
                    }
                    break;
                }
            }
        }
        if name != doc {
            out.push((name, text));
        }
    }
    out
}

/// The one replacement that turns `old` into `new`: the range of `old` that differs and its new text (common
/// start and end kept, on character boundaries).
pub fn one_edit(old: &str, new: &str) -> (Range<usize>, String) {
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let mut suffix = old[prefix..]
        .bytes()
        .rev()
        .zip(new[prefix..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
        suffix -= 1;
    }
    (
        prefix..old.len() - suffix,
        new[prefix..new.len() - suffix].to_owned(),
    )
}

/// The status line: the standard, how it is set up, and what else there is to say.
fn summary(changed: bool, to: CitationStandard, way: &str, more: Vec<String>) -> String {
    let key = if changed {
        K::SwitchNow
    } else {
        K::SwitchAlready
    };
    let first = notice_fill(key, &[("standard", &to.label()), ("way", &way)]);
    more.into_iter().fold(first, |said, next| {
        notice_fill(K::JoinSentences, &[("first", &said), ("second", &next)])
    })
}

/// Applies non-overlapping replacements (ranges in `text`), in any order.
fn apply(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, with) in edits {
        if range.start < at {
            continue;
        }
        out.push_str(&text[at..range.start]);
        out.push_str(&with);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests;
