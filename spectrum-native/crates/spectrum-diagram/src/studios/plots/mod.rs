//! Pure model, import and code conversion for the Plots & Data studio.

mod annotations;
mod canvas;
pub mod code;
pub mod eval;
mod files;
pub(crate) mod form;
pub mod import;
pub mod model;
pub mod parse;
mod series;
pub mod starters;
mod studio;
pub mod table_import;
mod typst;
mod typst_data;

pub use studio::Plots;

#[cfg(test)]
mod tests;

mod parse_tex;
mod parse_typst;
