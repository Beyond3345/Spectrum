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
pub(crate) mod unknown;

pub use checks::{CheckMessage, Checks, Count, FLOAT_KINDS, LabelCheck, UseCheck, WordCheck};
pub use compile::ConvertOptions;
pub use latex_to_typst::latex_to_typst;
pub use notes::Note;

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
    recheck: latex_to_typst::Recheck,
}

impl Conversion {
    /// The checks again on dir, a copy of the new project whose files have changed since (as the
    /// AI tidying asks).
    pub async fn recheck(&self, dir: &std::path::Path, options: &ConvertOptions) -> Checks {
        self.recheck.run(dir, options).await
    }
}
