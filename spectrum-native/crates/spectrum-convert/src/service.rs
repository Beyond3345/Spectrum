//! A LaTeX or Typst project converted into a new project of the other kind (2.8's
//! `convertService.js` and `routes/convert.js`): pandoc reads the prose, Spectrum's own rules write
//! every construct the two style guides have, and code checks that each label, reference,
//! citation, numbered equation and float came through. The source project is only read; the
//! result is built in a folder of its own.

pub(crate) mod checks;
pub(crate) mod common;
pub(crate) mod compile;
pub(crate) mod notes;
pub(crate) mod unknown;

pub use checks::{CheckMessage, Checks, Count, FLOAT_KINDS, LabelCheck, UseCheck, WordCheck};
pub use compile::ConvertOptions;
pub use notes::Note;
