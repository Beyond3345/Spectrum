//! What every drawing on a TikZ grid shares (session 9c; the Circuits studio is built on it, and
//! Structures, Maths and Graphs reuse it): points on the 0.25 cm grid with y up, numbers as the
//! code writes them, Annotate ([`annotate`]), the symbols TeX draws for the canvas ([`symbols`])
//! and labels sketched as they print ([`text`]).

pub mod annotate;
pub mod colour;
pub mod sets;
pub mod symbols;
pub mod text;

use serde::{Deserialize, Serialize};

/// One grid step, in cm.
pub const GRID_CM: f64 = 0.25;
/// PDF points (72 an inch) in a grid step.
pub const PT_PER_GRID: f64 = GRID_CM / 2.54 * 72.;
/// Screen pixels in a grid step at 100 % (2.8's).
pub const GRID_PX: f32 = 10.;

/// A point in grid steps with y up, as TikZ draws it and 2.8's models keep it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    #[must_use]
    pub fn minus(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    /// On the canvas: y down, f32.
    pub fn on_canvas(self) -> crate::scene::Pt {
        crate::scene::Pt::new(f(self.x), f(-self.y))
    }

    /// A canvas point back in the drawing.
    pub fn from_canvas(p: crate::scene::Pt) -> Self {
        Self::new(f64::from(p.x), f64::from(-p.y))
    }
}

/// A box in grid steps, y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "grid units, far inside f32"
)]
pub const fn f(value: f64) -> f32 {
    value as f32
}

/// A number as the code writes it: three decimals at most, no `-0`, as JavaScript prints it.
pub fn num(value: f64) -> String {
    // JavaScript's Math.round: halves go up
    let rounded = (value * 1000. + 0.5).floor() / 1000.;
    crate::format::js_number(if rounded == 0. { 0. } else { rounded })
}

/// A grid point as a TikZ coordinate in cm: `(1.5,-0.25)`.
pub fn coordinate(p: P) -> String {
    format!("({},{})", num(p.x * GRID_CM), num(p.y * GRID_CM))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_2_8_wrote_them() {
        assert_eq!(num(1.), "1");
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(0.1 + 0.2), "0.3");
        assert_eq!(num(-1.23456), "-1.235");
        assert_eq!(coordinate(P::new(6., -1.)), "(1.5,-0.25)");
    }
}
