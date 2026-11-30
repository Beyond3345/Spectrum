//! What the maths presets (conics, linear transformation) share (2.8's `form/plane.ts`): a view
//! of the x–y plane fitted to what is drawn, its axes as the MATH2150 notes draw them (through
//! the origin, with arrows, x and y at the tips), and lines cut to the view.

use super::writer::fmt_to;
use super::writer::{Pattern, Sc, max_of, min_of, replace_all};
use crate::studios::kit::{P, at, num};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// The box around some points.
fn box_of(pts: &[P]) -> View {
    View {
        x0: min_of(pts.iter().map(|p| p.x)),
        x1: max_of(pts.iter().map(|p| p.x)),
        y0: min_of(pts.iter().map(|p| p.y)),
        y1: max_of(pts.iter().map(|p| p.y)),
    }
}

/// The view for what is drawn: its box (never thinner than `least`), with the origin when that is
/// no further away than the box is wide, and a margin all round.
pub(crate) fn view_of(pts: &[P], least: f64) -> View {
    let mut b = box_of(pts);
    let size = (b.x1 - b.x0).max(b.y1 - b.y0).max(least);
    let away = b.x0.max(0.).max(-b.x1).hypot(b.y0.max(0.).max(-b.y1));
    if away <= size {
        b = box_of(&[P::new(b.x0, b.y0), P::new(b.x1, b.y1), P::new(0., 0.)]);
    }
    let pad = 0.12 * (b.x1 - b.x0).max(b.y1 - b.y0).max(least);
    // a view of one line (a single point's, say) still has both ways to look
    let thin = |lo: f64, hi: f64| if hi - lo < least { least / 2. } else { 0. };
    View {
        x0: b.x0 - pad - thin(b.x0, b.x1),
        x1: b.x1 + pad + thin(b.x0, b.x1),
        y0: b.y0 - pad - thin(b.y0, b.y1),
        y1: b.y1 + pad + thin(b.y0, b.y1),
    }
}

/// The part of the line through p along d that is inside the view (Liang–Barsky), or none when it
/// misses it.
pub(crate) fn clip_line(p: P, d: P, v: View) -> Option<(P, P)> {
    let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
    for (num, den) in [
        (p.x - v.x0, -d.x),
        (v.x1 - p.x, d.x),
        (p.y - v.y0, -d.y),
        (v.y1 - p.y, d.y),
    ] {
        if den.abs() < 1e-12 {
            if num < 0. {
                return None;
            }
            continue;
        }
        if den < 0. {
            t0 = t0.max(num / den);
        } else {
            t1 = t1.min(num / den);
        }
    }
    (t0 < t1).then(|| {
        (
            P::new(p.x + d.x * t0, p.y + d.y * t0),
            P::new(p.x + d.x * t1, p.y + d.y * t1),
        )
    })
}

/// A step of 1, 2 or 5 times a power of ten, the nearest to raw.
pub(crate) fn nice_step(raw: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation, reason = "a power of ten's exponent")]
    let pow = 10f64.powi(raw.log10().floor() as i32);
    let f = raw / pow;
    let nice = if f < 1.5 {
        1.
    } else if f < 3.5 {
        2.
    } else if f < 7.5 {
        5.
    } else {
        10.
    };
    nice * pow
}

pub(crate) struct PlaneOptions {
    pub ticks: bool,
    pub colour: &'static str,
    pub size: f64,
    pub most: f64,
}

impl Default for PlaneOptions {
    fn default() -> Self {
        Self {
            ticks: false,
            colour: "black",
            size: 7.,
            most: f64::INFINITY,
        }
    }
}

/// The plane a preset draws on: its scale and where the view starts, to take the plane's units
/// to the picture's cm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plane {
    pub k: f64,
    x0: f64,
    y0: f64,
}

impl Plane {
    pub fn to(&self, p: P) -> P {
        P::new((p.x - self.x0) * self.k, (p.y - self.y0) * self.k)
    }
}

/// The plane's scale (the view's longer side `size` cm, at most `most` cm a unit) and its axes
/// through the origin, or along the view's nearest edge when the origin is outside it, with
/// numbers on them when asked.
pub(crate) fn plane(sc: &mut Sc, v: View, options: &PlaneOptions) -> Plane {
    let PlaneOptions {
        ticks,
        colour,
        size,
        most,
    } = *options;
    let k = most.min(size / (v.x1 - v.x0).max(v.y1 - v.y0));
    let plane = Plane {
        k,
        x0: v.x0,
        y0: v.y0,
    };
    let to = |p: P| plane.to(p);
    let o = P::new(0f64.max(v.x0).min(v.x1), 0f64.max(v.y0).min(v.y1));
    let (l, r, b, t) = (
        to(P::new(v.x0, o.y)),
        to(P::new(v.x1, o.y)),
        to(P::new(o.x, v.y0)),
        to(P::new(o.x, v.y1)),
    );
    sc.add("% Axes");
    sc.add(format!("\\draw[->, {colour}] {} -- {};", at(l), at(r)));
    sc.add(format!("\\draw[->, {colour}] {} -- {};", at(b), at(t)));
    sc.seg(&[l, r], false);
    sc.seg(&[b, t], false);
    sc.label(r, "$x$", P::new(1., 0.), true, None);
    sc.label(t, "$y$", P::new(0., 1.), true, None);
    if ticks {
        let step = nice_step((v.x1 - v.x0).max(v.y1 - v.y0) / 6.);
        // the numbers between the view's edges, but for the one where the axes cross and any
        // under an arrow's tip
        let marks = |lo: f64, hi: f64, cross: f64| {
            let mut out = Vec::new();
            let mut n = ((lo + 0.25 / k) / step).ceil();
            while n * step <= hi - 0.45 / k {
                if (n * step - cross).abs() > step / 2. {
                    out.push(n * step);
                }
                n += 1.;
            }
            out
        };
        let (xs, ys) = (marks(v.x0, v.x1, o.x), marks(v.y0, v.y1, o.y));
        let list = |values: &[f64], cm: &dyn Fn(f64) -> f64| {
            values
                .iter()
                .map(|value| format!("{}/{}", num(cm(*value)), fmt_to(*value, 6)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let o2 = to(o);
        if !xs.is_empty() {
            sc.add(format!(
                "\\foreach \\x/\\n in {{{}}} \\draw[{colour}] (\\x,{}) -- (\\x,{}) node[anchor=north, font=\\scriptsize, inner sep=1.5pt] {{$\\n$}};",
                list(&xs, &|x| to(P::new(x, 0.)).x),
                num(o2.y + 0.06),
                num(o2.y - 0.06)
            ));
        }
        if !ys.is_empty() {
            sc.add(format!(
                "\\foreach \\y/\\n in {{{}}} \\draw[{colour}] ({},\\y) -- ({},\\y) node[anchor=east, font=\\scriptsize, inner sep=1.5pt] {{$\\n$}};",
                list(&ys, &|y| to(P::new(0., y)).y),
                num(o2.x + 0.06),
                num(o2.x - 0.06)
            ));
        }
        // each number's box (about 1.3 mm a character at \scriptsize, a minus sign 2 mm), which
        // the labels keep clear of
        let wide = |value: f64| {
            #[allow(clippy::cast_precision_loss, reason = "a number's length")]
            let length = fmt_to(value, 6).encode_utf16().count() as f64;
            length * 0.13 + if value < 0. { 0.07 } else { 0. }
        };
        let mut boxed = |x0: f64, x1: f64, y0: f64, y1: f64| {
            sc.area(vec![
                P::new(x0, y0),
                P::new(x1, y0),
                P::new(x1, y1),
                P::new(x0, y1),
            ]);
        };
        for x in &xs {
            let (c, w) = (to(P::new(*x, 0.)).x, wide(*x));
            boxed(c - w / 2., c + w / 2., o2.y - 0.34, o2.y + 0.06);
        }
        for y in &ys {
            let (c, w) = (to(P::new(0., *y)).y, wide(*y));
            boxed(o2.x - 0.12 - w, o2.x + 0.06, c - 0.11, c + 0.11);
        }
    }
    plane
}

/// A line of working as the code's comment has it: without its TeX.
pub(crate) fn plain(tex: &str) -> String {
    static FRAC: Pattern = LazyLock::new(|| Regex::new(r"\\frac\{([^{}]*)\}\{([^{}]*)\}").ok());
    static BOLD: Pattern = LazyLock::new(|| Regex::new(r"\\mathbf\{([^{}]*)\}").ok());
    static MARKS: Pattern = LazyLock::new(|| Regex::new(r"[$\\]").ok());
    let expand = |pattern: &Pattern, text: &str, with: &str| match pattern.as_ref() {
        Some(re) => re.replace_all(text, with).into_owned(),
        None => text.to_owned(),
    };
    let text = expand(&FRAC, tex, "(${1})/${2}");
    let text = expand(&BOLD, &text, "${1}");
    let text = text.replace("^\\circ", " degrees").replace("\\pm", "+/-");
    replace_all(&MARKS, &text, "")
}
