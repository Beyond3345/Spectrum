//! The forces along a piece are polynomials in the distance along it: their values, roots and
//! extremes.

pub(crate) fn eval_poly(c: &[f64], s: f64) -> f64 {
    c.iter().rev().fold(0., |acc, k| acc * s + k)
}

fn derivative(c: &[f64]) -> Vec<f64> {
    c.iter()
        .enumerate()
        .skip(1)
        .map(|(i, k)| k * f64::from(u32::try_from(i).unwrap_or(0)))
        .collect()
}

/// The real roots of a polynomial of degree at most two strictly inside (0, L).
pub(crate) fn roots_inside(c: &[f64], l: f64) -> Vec<f64> {
    let at = |i: usize| c.get(i).copied().unwrap_or(0.);
    let (c0, c1, c2) = (at(0), at(1), at(2));
    let scale = c0.abs().max(c1.abs() * l).max(c2.abs() * l * l);
    if scale == 0. || scale.is_nan() {
        return Vec::new();
    }
    let mut roots = if c2.abs() * l * l < 1e-12 * scale {
        if c1.abs() * l < 1e-12 * scale {
            Vec::new()
        } else {
            vec![-c0 / c1]
        }
    } else {
        let disc = c1 * c1 - 4. * c2 * c0;
        if disc >= 0. {
            vec![
                (-c1 + disc.sqrt()) / (2. * c2),
                (-c1 - disc.sqrt()) / (2. * c2),
            ]
        } else {
            Vec::new()
        }
    };
    roots.retain(|r| *r > l * 1e-9 && *r < l * (1. - 1e-9));
    roots.sort_by(f64::total_cmp);
    roots
}

/// Where a force polynomial has an extreme inside its piece: the roots of its derivative.
pub(crate) fn extremes_inside(c: &[f64], l: f64) -> Vec<f64> {
    roots_inside(&derivative(c), l)
}
