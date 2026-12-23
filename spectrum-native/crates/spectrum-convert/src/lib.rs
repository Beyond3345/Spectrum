//! LaTeX and Typst conversion, and Jyutping.
//!
//! A port of Spectrum 2.8.1's converter (`apps/backend/src/services/convert*`): pandoc reads the
//! prose, Spectrum's own rules write every construct the two style guides have, and checks count
//! what came through. Jyutping is 2.8's xjyutping support (`latex/jyutping.js`,
//! `services/jyutpingService.js`).

mod error;
pub mod floats;
mod js;
pub mod jyutping;
mod latex_read;
mod maths;
mod regions;
mod service;
mod tex;
pub mod tidy;
mod to_latex;
mod to_typst;
mod typst_read;
mod units;

/// No table or grid of a document converted has more columns than this: one that does is a typo or a test, and laying
/// it out takes minutes and gigabytes.
pub(crate) const MAX_COLUMNS: usize = 1000;

pub use error::ConvertError;
pub use regions::Region;
pub use service::{
    CheckMessage, Checks, Conversion, ConvertOptions, ConvertedProject, Count, FLOAT_KINDS,
    LabelCheck, Note, Target, UseCheck, WordCheck, convert_project, latex_to_typst, typst_to_latex,
};
