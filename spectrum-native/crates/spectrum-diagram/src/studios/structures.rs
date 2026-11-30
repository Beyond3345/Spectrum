//! Structures & Mechanics (Blueprint 9B, session 9d): beams, trusses and frames solved live, with
//! Mohr's circle and the fluid statics figures on their own sub-tabs.
//!
//! A structure drawing is 2.8's `structures` mode: its model, its solver and the TikZ it writes
//! ported verbatim (`model`, `solve`, `draw`, `code`), with the canvas, tools, inspector and
//! Style on the frame's `Studio`. A `form` drawing (Mohr's circle, the gate, the manometer, the
//! tank, the floating body) goes to [`form`].

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::manual_midpoint,
    reason = "the formulae keep the letters and the arithmetic 2.8's code gives them"
)]

mod code;
mod draw;
mod edit;
mod looks;
mod model;
mod solve;
pub(crate) mod symbols;

#[cfg(test)]
mod tests;
