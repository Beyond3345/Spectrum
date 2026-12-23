//! The solve's small matrices: an element's stiffness and consistent loads, released ends folded
//! in by static condensation, and Gaussian elimination with partial pivoting.

use crate::studios::structures::model::Member;

/// Members are this much stiffer along their length than across, times the largest EI, unless
/// EA says otherwise: rigid, as by hand.
pub(super) const AXIAL: f64 = 1e4;

pub(super) struct Element<'a> {
    pub member: &'a Member,
    pub s0: f64,
    pub l: f64,
    pub nodes: [usize; 2],
    pub released: [bool; 2],
    pub bar: bool,
    /// The ends whose shear is released (they slide square to the member).
    pub slid: [bool; 2],
    pub ei: f64,
    pub ea: f64,
    pub c: f64,
    pub s: f64,
    /// Distributed load at each end, along (p) and across (q) the member, per real length.
    pub p: [f64; 2],
    pub q: [f64; 2],
}

pub(super) type M6 = [[f64; 6]; 6];

/// A 6×6 element stiffness in local freedoms (u, v, θ at a, then b).
pub(super) fn local_stiffness(e: &Element, l: f64) -> M6 {
    let ea = (e.ea * AXIAL) / l;
    let mut k = [[0.; 6]; 6];
    k[0][0] = ea;
    k[3][3] = ea;
    k[0][3] = -ea;
    k[3][0] = -ea;
    if e.bar {
        return k;
    }
    let (a, b, c, d) = (
        (12. * e.ei) / l.powf(3.),
        (6. * e.ei) / l.powf(2.),
        (4. * e.ei) / l,
        (2. * e.ei) / l,
    );
    for (i, j, v) in [
        (1, 1, a),
        (1, 2, b),
        (1, 4, -a),
        (1, 5, b),
        (2, 2, c),
        (2, 4, -b),
        (2, 5, d),
        (4, 4, a),
        (4, 5, -b),
        (5, 5, c),
    ] {
        k[i][j] = v;
        k[j][i] = v;
    }
    k
}

/// The consistent loads at the ends of a piece with linear distributed loads.
pub(super) fn local_loads(p: [f64; 2], q: [f64; 2], l: f64, bar: bool) -> [f64; 6] {
    let mut f = [
        l * (2. * p[0] + p[1]) / 6.,
        0.,
        0.,
        l * (p[0] + 2. * p[1]) / 6.,
        0.,
        0.,
    ];
    if bar {
        return f;
    }
    f[1] = (l * (7. * q[0] + 3. * q[1])) / 20.;
    f[2] = (l * l * (3. * q[0] + 2. * q[1])) / 60.;
    f[4] = (l * (3. * q[0] + 7. * q[1])) / 20.;
    f[5] = (-l * l * (2. * q[0] + 3. * q[1])) / 60.;
    f
}

/// The inverse of a small matrix (the released freedoms of one piece), by Gauss–Jordan; `Err` is the
/// freedom nothing holds once the ones before it are let go.
pub(super) fn invert_small(m: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, usize> {
    let n = m.len();
    let mut a: Vec<Vec<f64>> = m
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut wide = row.clone();
            wide.extend((0..n).map(|j| if i == j { 1. } else { 0. }));
            wide
        })
        .collect();
    for col in 0..n {
        let mut best = col;
        for r in 0..n {
            if r >= col && a[r][col].abs() > a[best][col].abs() {
                best = r;
            }
        }
        a.swap(col, best);
        let pivot = a[col][col];
        let largest = m.iter().fold(0., |max: f64, row| max.max(row[col].abs()));
        if pivot.abs() <= largest * 1e-9 {
            return Err(col);
        }
        for v in &mut a[col] {
            *v /= pivot;
        }
        for r in 0..n {
            if r != col {
                let factor = a[r][col];
                let pivot_row = a[col].clone();
                for (v, p) in a[r].iter_mut().zip(&pivot_row) {
                    *v -= factor * p;
                }
            }
        }
    }
    Ok(a.into_iter().map(|row| row[n..].to_vec()).collect())
}

/// Static condensation of the released freedoms: k and f with those rows and columns folded in;
/// `Err` is the released freedom that leaves the piece free to move by itself.
pub(super) fn condense(k: &M6, f: &[f64; 6], released: &[usize]) -> Result<(M6, [f64; 6]), usize> {
    if released.is_empty() {
        return Ok((*k, *f));
    }
    let keep: Vec<usize> = (0..6).filter(|i| !released.contains(i)).collect();
    let rr: Vec<Vec<f64>> = released
        .iter()
        .map(|i| released.iter().map(|j| k[*i][*j]).collect())
        .collect();
    let inv = invert_small(&rr).map_err(|loose| released[loose])?;
    let mut kc = [[0.; 6]; 6];
    let mut fc = [0.; 6];
    for &i in &keep {
        // row i's coupling to the released freedoms, times inverse
        let w: Vec<f64> = (0..released.len())
            .map(|a| {
                released
                    .iter()
                    .enumerate()
                    .fold(0., |sum, (b, r)| sum + k[i][*r] * inv[b][a])
            })
            .collect();
        for &j in &keep {
            kc[i][j] = k[i][j]
                - released
                    .iter()
                    .enumerate()
                    .fold(0., |sum, (a, r)| sum + w[a] * k[*r][j]);
        }
        fc[i] = f[i]
            - released
                .iter()
                .enumerate()
                .fold(0., |sum, (a, r)| sum + w[a] * f[*r]);
    }
    Ok((kc, fc))
}

/// Solves A x = b by Gaussian elimination with partial pivoting; `Err` is a column with no
/// usable pivot.
pub(super) fn gauss(
    mut a: Vec<Vec<f64>>,
    mut b: Vec<f64>,
    tolerance: f64,
) -> Result<Vec<f64>, usize> {
    let n = b.len();
    for col in 0..n {
        let mut best = col;
        for r in col + 1..n {
            if a[r][col].abs() > a[best][col].abs() {
                best = r;
            }
        }
        if a[best][col].abs() < tolerance {
            return Err(col);
        }
        a.swap(col, best);
        b.swap(col, best);
        for r in col + 1..n {
            let factor = a[r][col] / a[col][col];
            if factor == 0. || factor.is_nan() {
                continue;
            }
            let pivot_row = a[col].clone();
            for c in col..n {
                a[r][c] -= factor * pivot_row[c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = vec![0.; n];
    for r in (0..n).rev() {
        let mut sum = b[r];
        for c in r + 1..n {
            sum -= a[r][c] * x[c];
        }
        x[r] = sum / a[r][r];
    }
    Ok(x)
}

pub(super) fn transform(e: &Element) -> M6 {
    let mut t = [[0.; 6]; 6];
    for o in [0, 3] {
        t[o][o] = e.c;
        t[o][o + 1] = e.s;
        t[o + 1][o] = -e.s;
        t[o + 1][o + 1] = e.c;
        t[o + 2][o + 2] = 1.;
    }
    t
}
