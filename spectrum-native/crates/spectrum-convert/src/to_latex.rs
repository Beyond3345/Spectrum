//! Typst to LaTeX for documents written to the house Typst style, read with Typst's own parser
//! (`typst_read`): 2.8's `services/convert/toLatex.js`. The pre-pass walks each file's syntax
//! tree: the preamble's rules become facts, every house construct (headings, equations, figures,
//! tables, listings, pseudocode, theorems, the title block, units, references and citations) is
//! held as a token, the document's own simple functions are expanded, and what LaTeX cannot have
//! (a package's drawing, Typst scripting) becomes a picture Typst compiles. What is left for
//! pandoc is plain Typst prose, which it writes with each held piece as LaTeX in one run, and the
//! house writers of the LaTeX style put the constructs back. Pure: the caller runs pandoc and
//! Typst (`service::typst_to_latex`).

mod algorithm;
mod assemble;
mod constructs;
mod embedded;
mod emit;
mod facts;
mod figures;
mod inline;
mod inline_code;
mod jsre;
mod preamble;
mod prose;
mod regions;
mod render;
mod render_figure;
mod state;
mod tables;
#[cfg(test)]
mod tests;
mod units;
mod values;

pub(crate) use assemble::assemble_latex;
pub(crate) use emit::prepare_typst;
pub(crate) use facts::{Facts, latex_paper, typst_facts};
pub(crate) use jsre::re;
pub(crate) use preamble::{babel_of, cjk_in, latex_preamble, letters_in, no_code_letter};
pub(crate) use prose::{typst_algorithms, typst_prose};
pub(crate) use regions::mark_typst_input;
pub(crate) use state::{Ctx, Kind, Picture, SourceClass, State, TexSource, out_path, typst_path};
