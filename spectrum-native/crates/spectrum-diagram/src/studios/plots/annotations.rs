use std::collections::HashMap;

use crate::studios::kit::{label_tex, tikz_colour};

use super::canvas::compute_bounds;
use super::code::{fallback, or};
use super::eval::Expression;
use super::model::{Annotation, AnnotationKind, PlotModel, Source};
use super::series::{exact, line_samples, near, paths_of, range};

#[allow(
    clippy::too_many_lines,
    reason = "the annotation forms share the same coordinates and options"
)]
pub(crate) fn annotation_lines(
    a: &Annotation,
    model: &PlotModel,
    functions: &HashMap<&str, String>,
) -> Vec<String> {
    let name = format!("spx-{}", a.id);
    let f = functions.get(a.series.as_str());
    let text = label_tex(a.text.trim());
    let colour = if a.colour.is_empty() {
        String::new()
    } else {
        format!("color={}", tikz_colour(&a.colour))
    };
    let opts = |more: &[&str]| {
        more.iter()
            .copied()
            .chain([colour.as_str()])
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let start = Expression::constant(&a.at);
    let end = Expression::constant(&a.to);
    let on_path = |id: &str| {
        !id.is_empty()
            && model
                .series
                .iter()
                .any(|s| s.id == id && s.source != Source::Function)
    };
    if a.kind == AnnotationKind::Area && (on_path(&a.series) || on_path(&a.series2)) {
        return area_between_paths(
            a,
            model,
            functions,
            &name,
            start.zip(end).filter(|(lo, hi)| hi - lo != 0.),
            on_path,
        );
    }
    let Some(x0) = start else {
        return Vec::new();
    };
    // the size of the curve's own range is what a place on it is read against
    let width = model
        .series
        .iter()
        .find(|s| s.id == a.series)
        .map(|s| (fallback(&s.to, 2.) - fallback(&s.from, -2.)).abs())
        .filter(|w| *w != 0.);
    let scale = if a.kind == AnnotationKind::Line {
        compute_bounds(model).span(a.axis == "y")
    } else {
        width
    };
    // on a log axis a place is read against itself
    let log = model.xmode == "log" && !(a.kind == AnnotationKind::Line && a.axis == "y");
    let place = |v| near(v, scale.filter(|_| !log).unwrap_or(v));
    let x = place(x0);
    // where a line on a log axis may start: with its curve, or a decade before it
    let least = (model.series.iter().find(|s| s.id == a.series))
        .and_then(|s| Expression::constant(&s.from))
        .filter(|from| *from > 0. && *from <= x0)
        .unwrap_or(x0 / 10.);
    if a.kind == AnnotationKind::Line {
        // only where the line is counts; the other number must be one TeX can reach
        let other = compute_bounds(model).one_or_near(a.axis != "y");
        let (at, projection, place) = if a.axis == "y" {
            (format!("{other},{x}"), "-|", "above left")
        } else {
            (format!("{x},{other}"), "|-", "below right")
        };
        let note = if text.is_empty() {
            String::new()
        } else {
            format!(" node[pos=1, {place}] {{{text}}}")
        };
        return vec![
            format!(r"\coordinate ({name}) at (axis cs:{at});"),
            format!(r"\coordinate ({name}-a) at (rel axis cs:0,0);"),
            format!(r"\coordinate ({name}-b) at (rel axis cs:1,1);"),
            format!(
                r"\draw[{}] ({name} {projection} {name}-a) -- ({name} {projection} {name}-b){note};",
                opts(&["dashed"])
            ),
        ];
    }
    let Some(f) = f else {
        return Vec::new();
    };
    let mark = |points: &[f64]| {
        let locations = points
            .iter()
            .map(|&v| place(v))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            r"\addplot[{}, samples at={{{locations}}}] {{{f}(x)}};",
            opts(&["only marks", "mark=*", "forget plot"])
        )
    };
    let point = || {
        format!(
            r"\addplot[draw=none, forget plot, samples at={{{x}}}] {{{f}(x)}} coordinate[pos=0] ({name});"
        )
    };
    let node = |place| {
        format!(
            r"\node[{}] at ({name}) {{{text}}};",
            opts(&[or(&a.place, place)])
        )
    };
    let line = |lo: f64, hi: f64, slope: &str| {
        let domain = if log {
            format!("domain={}:{}", place(lo.max(least)), place(hi))
        } else {
            format!("domain={}", range(lo, hi))
        };
        let samples = format!("samples={}", line_samples(model));
        format!(
            r"\addplot[{}] {{{f}({x})+{slope}*(x-({x}))}};",
            opts(&["forget plot", &domain, &samples])
        )
    };
    if log && x0.min(end.unwrap_or(x0)) <= 0. {
        // a log axis has no place for it
        return Vec::new();
    }
    match a.kind {
        AnnotationKind::Point => {
            let base = if !matches!(model.axes.as_str(), "" | "box")
                && model.xmode != "log"
                && model.ymode != "log"
            {
                "axis cs:0,0"
            } else {
                "rel axis cs:0,0"
            };
            let mut lines = vec![
                point(),
                format!(r"\coordinate ({name}-o) at ({base});"),
                format!(
                    r"\draw[{}] ({name} -| {name}-o) -- ({name}) -- ({name} |- {name}-o);",
                    opts(&["dashed"])
                ),
                mark(&[x0]),
            ];
            if !text.is_empty() {
                lines.push(node("above right"));
            }
            lines
        }
        AnnotationKind::Tangent => {
            let half = width.unwrap_or(4.) / 4.;
            let h = if log {
                1e-3 * x0
            } else {
                slope_step(x0, 4. * half)
            };
            let h = near(h, h);
            let slope = format!("({f}({x}+{h})-{f}({x}-{h}))/(2*{h})");
            vec![line(x0 - half, x0 + half, &slope), mark(&[x0])]
        }
        AnnotationKind::Secant => {
            let Some(x1) = end.filter(|&v| v - x0 != 0.) else {
                return Vec::new();
            };
            let over = (x1 - x0).abs() / 4.;
            let slope = format!("({f}({})-{f}({x}))/({})", place(x1), near(x1 - x0, x1 - x0));
            vec![
                line(x0.min(x1) - over, x0.max(x1) + over, &slope),
                mark(&[x0, x1]),
            ]
        }
        AnnotationKind::Area => {
            let Some(x1) = end else {
                return Vec::new();
            };
            let range = range(x0.min(x1), x0.max(x1));
            let fill = fill(a);
            if let Some(g) = functions.get(a.series2.as_str()) {
                vec![
                    function_path(&format!("{name}-a"), &range, f),
                    function_path(&format!("{name}-b"), &range, g),
                    format!(
                        r"\addplot[{fill}, fill opacity=0.3, forget plot] fill between[of={name}-a and {name}-b];"
                    ),
                ]
            } else {
                vec![format!(
                    r"\addplot[{fill}, fill opacity=0.3, draw=none, forget plot, domain={range}, samples=50] {{{f}(x)}} \closedcycle;"
                )]
            }
        }
        AnnotationKind::Label => vec![point(), node("above")],
        AnnotationKind::Line => Vec::new(),
    }
}

/// How far to each side a tangent looks for its slope: a thousandth of where it is, or of the
/// curve's `width` when that would be a good part of it.
pub(crate) fn slope_step(x: f64, width: f64) -> f64 {
    let step = 1e-3 * x.abs().max(1.);
    if step > width / 100. {
        1e-3 * width
    } else {
        step
    }
}

fn fill(a: &Annotation) -> String {
    format!("fill={}", tikz_colour(or(&a.colour, "gray")))
}

fn function_path(name: &str, range: &str, f: &str) -> String {
    format!(
        r"\addplot[draw=none, forget plot, name path={name}, domain={range}, samples=50] {{{f}(x)}};"
    )
}

/// The area between two curves of which one at least is drawn as named paths: a fill for each pair of
/// their pieces that meet.
fn area_between_paths(
    a: &Annotation,
    model: &PlotModel,
    functions: &HashMap<&str, String>,
    name: &str,
    range: Option<(f64, f64)>,
    on_path: impl Fn(&str) -> bool,
) -> Vec<String> {
    type Ends = Option<(f64, f64)>;
    if !on_path(&a.series) && !functions.contains_key(a.series.as_str()) {
        return Vec::new();
    }
    let both = |a: Ends, b: Ends| match (a, b) {
        (Some(a), Some(b)) => Some((a.0.max(b.0), a.1.min(b.1))),
        (a, b) => a.or(b),
    };
    let range = range.map(|(lo, hi)| (lo.min(hi), lo.max(hi)));
    let pieces = |id: &str| {
        let series = model.series.iter().find(|s| s.id == id);
        series.filter(|_| on_path(id)).map(paths_of)
    };
    let (first, second) = (pieces(&a.series), pieces(&a.series2));
    // a curve with no path of its own is drawn as one, as far as the area or the other's pieces go
    let covered = |paths: &Option<Vec<(String, Ends)>>| {
        let ends = paths.iter().flatten().filter_map(|(_, ends)| *ends);
        ends.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    };
    let across = range.or_else(|| covered(&first).or(covered(&second)));
    let mut lines = Vec::new();
    let mut own = |id: &str, suffix| {
        let (lo, hi) = across?;
        let (lo, hi) = (exact(lo), exact(hi));
        let name = format!("{name}-{suffix}");
        lines.push(if let Some(f) = functions.get(id) {
            function_path(&name, &format!("{lo}:{hi}"), f)
        } else {
            format!(r"\path[name path={name}] (axis cs:{lo},0) -- (axis cs:{hi},0);")
        });
        Some(vec![(name, None)])
    };
    let (Some(first), Some(second)) = (
        first.or_else(|| own(&a.series, 'a')),
        second.or_else(|| own(&a.series2, 'b')),
    ) else {
        return Vec::new();
    };
    for (one, reach) in &first {
        for (two, other) in &second {
            let part = both(range, both(*reach, *other));
            if part.is_some_and(|(lo, hi)| lo >= hi) {
                continue;
            }
            let clip = part.map_or_else(String::new, |(lo, hi)| {
                format!(", soft clip={{domain={}:{}}}", exact(lo), exact(hi))
            });
            lines.push(format!(
                r"\addplot[{}, fill opacity=0.3, forget plot] fill between[of={one} and {two}{clip}];",
                fill(a)
            ));
        }
    }
    lines
}
