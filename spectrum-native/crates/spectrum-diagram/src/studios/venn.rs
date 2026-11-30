//! Venn diagrams (Blueprint 9C, session 9e; 2.8's `form/venn` preset, row DC44): two or three sets
//! as circles, any region shaded, a count or a text in any region.
//!
//! 2.8 writes the figure from the form's values. `model` keeps 2.8's `{ preset, values }` byte for
//! byte (all eight regions' switches and counts, in the form's order), `geometry` works out each
//! region's boundary as arcs of the circles, so each shaded region is one `\fill` of its own, and
//! where a region's text has the most room, `code` writes the picture, and `parse` reads that
//! picture back into the values, which 2.8's Form mode never did.
//!
//! This is the backend of the session: the Maths studio hands its `venn` drawings here at
//! integration, and the canvas shades a region from `region_at` and `Values::set_shaded`.
//!
//! The circles are in cm, y up; each region is a bit mask (1 the first set, 2 the second, 4 the
//! third, 0 outside every set), as 2.8's `maskOf` has it.

#![allow(
    dead_code,
    reason = "the Maths studio hands its venn drawings here at integration; the checks read every part"
)]
#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "the geometry keeps the letters 2.8's code gives its circles and arcs"
)]

mod code;
mod geometry;
mod model;
mod parse;
#[cfg(test)]
mod tests;

#[allow(
    unused_imports,
    reason = "the form's API for the Maths studio at integration; the checks use it meanwhile"
)]
pub(crate) use self::{
    code::{code, draws, empty_model, region_at, toggle_region_at},
    model::{LABEL, PRESET, REGIONS, SHADES, Values, fields, set_field},
    parse::{Parsed, parse},
};
