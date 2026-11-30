//! Commutative diagrams (tikz-cd), the studio's backend (session 9e, DC46): maths objects on a
//! grid of rows and columns, with self-loops, shifted parallel arrows and labelled arrows of every
//! kind. The model and the code are 2.8's own (`modes/tikzcd/code.ts` and `examples.ts`), so a
//! `spectrum-diagram v1` drawing opens unchanged and 2.8 still reads what this build writes; the
//! parser reads a picture back onto the grid, keeping every line it doesn't write itself.
//!
//! Two arrow keys go beyond 2.8, written only when set: `dotted` (tikz-cd's `dotted`) and `bend`
//! (`bend left`, `bend right`). The frame's `Studio` is built on this module by session 9e's UI
//! pass; nothing here draws.
//!
//! - `model`: the grid, its arrows, 2.8's connect/copy/paste/delete, and the canvas's geometry
//!   (`direction`, `label_sides`, `hook_end`).
//! - `code`: the picture as tikz-cd (2.8's `cdCode`) and `code_of`, which puts kept lines back.
//! - `parse`: a picture read back onto the grid.
//! - `examples`: the starters' drawings and cards (2.8's `examples.ts` and `starters.ts`).

mod code;
mod examples;
mod model;
mod parse;
pub(crate) mod studio;

#[cfg(test)]
mod tests;

pub use self::code::{code, code_of};
pub use self::examples::{STARTERS, Starter, empty, exact_sequence, pullback, square};
pub use self::model::{
    Arrow, Bend, Cell, Kind, Loop, Model, Shift, Side, connect, copy, direction, hook_end,
    label_sides, next_id, paste, remove,
};
pub use self::parse::{parse, parse_model};
