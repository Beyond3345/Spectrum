//! Pure model, import and code conversion for the Plots & Data studio.

mod annotations;
pub mod code;
pub mod eval;
pub mod import;
pub mod model;
pub mod parse;
mod series;
pub mod starters;
mod typst;
mod typst_data;

#[cfg(test)]
mod tests;

mod parse_tex;
mod parse_typst;
