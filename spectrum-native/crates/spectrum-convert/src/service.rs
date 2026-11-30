//! A LaTeX or Typst project converted into a new project of the other kind (2.8's
//! `convertService.js` and `routes/convert.js`): pandoc reads the prose, Spectrum's own rules write
//! every construct the two style guides have, and code checks that each label, reference,
//! citation, numbered equation and float came through. The source project is only read; the
//! result is built in a folder of its own.

pub(crate) mod checks;
pub(crate) mod common;
pub(crate) mod compile;
mod latex_to_typst;
pub(crate) mod notes;
pub(crate) mod project;
mod typst_to_latex;
pub(crate) mod unknown;

pub use checks::{CheckMessage, Checks, Count, FLOAT_KINDS, LabelCheck, UseCheck, WordCheck};
pub use compile::ConvertOptions;
pub use latex_to_typst::latex_to_typst;
pub use notes::Note;
pub use project::{ConvertedProject, Target, convert_project};
pub use typst_to_latex::typst_to_latex;

/// A finished conversion: the new project's main file, what the checks counted, what was
/// approximated, the conversion record and the regions marked for tidying.
#[derive(Debug, Clone)]
pub struct Conversion {
    pub main_file: String,
    pub checks: Checks,
    pub notes: Vec<Note>,
    /// `.spectrum/conversion.json`, as written.
    pub record: serde_json::Value,
    pub regions: Vec<crate::Region>,
    recheck: Recheck,
}

/// What a conversion's checks need to run again, by direction.
#[derive(Debug, Clone)]
enum Recheck {
    ToTypst(Box<latex_to_typst::Recheck>),
    ToLatex(Box<typst_to_latex::Recheck>),
}

impl Conversion {
    /// The checks again on dir, a copy of the new project whose files have changed since (as the
    /// AI tidying asks).
    pub async fn recheck(&self, dir: &std::path::Path, options: &ConvertOptions) -> Checks {
        match &self.recheck {
            Recheck::ToTypst(r) => r.run(dir, options).await,
            Recheck::ToLatex(r) => r.run(dir, options).await,
        }
    }
}
