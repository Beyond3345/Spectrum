//! LaTeX and Typst conversion, and Jyutping.
//!
//! A port of Spectrum 2.8.1's converter (`apps/backend/src/services/convert*`): pandoc reads the
//! prose, Spectrum's own rules write every construct the two style guides have, and checks count
//! what came through. Jyutping is 2.8's xjyutping support (`latex/jyutping.js`,
//! `services/jyutpingService.js`).

#[allow(dead_code, reason = "the converters calling it are merged next")]
mod error;
pub mod floats;
mod js;
pub mod jyutping;
#[allow(dead_code, reason = "the converters calling it are merged next")]
mod latex_read;
mod maths;
#[allow(dead_code, reason = "the converters calling it are merged next")]
mod regions;
#[allow(dead_code, reason = "the converters calling it are merged next")]
mod service;
#[allow(dead_code, reason = "the converters calling it are merged next")]
mod tex;
mod to_typst;
#[allow(dead_code, reason = "the converters calling it are merged next")]
mod typst_read;
#[allow(dead_code, reason = "the converters calling it are merged next")]
mod units;

pub use error::ConvertError;
pub use regions::Region;
pub use service::{
    CheckMessage, Checks, Conversion, ConvertOptions, Count, FLOAT_KINDS, LabelCheck, Note,
    UseCheck, WordCheck, latex_to_typst,
};
