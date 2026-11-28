//! LaTeX and Typst conversion, and Jyutping.
//!
//! A port of Spectrum 2.8.1's converter (`apps/backend/src/services/convert*`): pandoc reads the
//! prose, Spectrum's own rules write every construct the two style guides have, and checks count
//! what came through. Jyutping is 2.8's xjyutping support (`latex/jyutping.js`,
//! `services/jyutpingService.js`).

mod error;
pub mod floats;
pub mod jyutping;
mod maths;

pub use error::ConvertError;
