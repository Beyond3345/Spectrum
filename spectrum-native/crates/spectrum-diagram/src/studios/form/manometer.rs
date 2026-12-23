//! A manometer (2.8's `form/manometer.ts`), written as the course solves one: a walk from one end
//! to the other through up to four columns of fluid, each going down (adding ρgh) or up (taking it
//! away). A U-tube, a differential manometer between two pipes, an inverted U-tube and a
//! multi-fluid one are all such walks: the tube turns where the walk does, at the bottom of a U
//! (filled with the denser fluid there) or the top of an inverted one (the lighter), with a dashed
//! line across at the level where the pressures are equal.

use super::presets::{Drawn, FormField, Preset, Values, own};
use super::writer::{
    Fluid, G, Sc, Si, fluid, fluid_fields, fluid_of, fmt, fmt_to, js_trim, look_field, max_of,
    min_of, picture_of, pressure, results, results_field,
};
use crate::studios::kit::labels::ShapeItem;
use crate::studios::kit::{P, at, label_tex};
use serde_json::{Map, Value, json};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Column {
    pub rho: f64,
    pub h: f64,
    pub down: bool,
}

/// P at the end less P at the start, Pa: ρgh for each column going down, less it for each going up.
pub(crate) fn pressure_walk(columns: &[Column], g: f64) -> f64 {
    columns.iter().fold(0., |sum, c| {
        let way = if c.down { 1. } else { -1. };
        sum + way * c.rho * g * c.h
    })
}

fn unit_metres(unit: &str) -> Option<f64> {
    match unit {
        "m" => Some(1.),
        "cm" => Some(0.01),
        "mm" => Some(0.001),
        _ => None,
    }
}

const COLUMNS: [usize; 4] = [1, 2, 3, 4];

/// Column i is shown: the first always, a later one when each column before it names a fluid.
fn in_walk(v: &Values, i: usize) -> bool {
    // 2.8's COLUMNS.slice(1, i - 1): the columns from the second to the one before i
    (2..i).all(|j| !v.is(&format!("fluid{j}"), "none"))
}

struct Col {
    fluid: Fluid,
    h: f64,
    down: bool,
}

struct Piece {
    path: String,
    fluid: Fluid,
    mid: P,
    side: P,
}

struct End {
    name: String,
    open: bool,
    x: f64,
    y: f64,
    away: f64,
}

#[allow(
    clippy::too_many_lines,
    reason = "one picture, written top to bottom as 2.8 wrote it"
)]
pub(crate) fn manometer_drawing(values: &Values, style: &Map<String, Value>) -> Drawn {
    let si = Si::new(style);
    let look = values.text("look");
    let unit = Some(values.text("unit"))
        .filter(|u| unit_metres(u).is_some())
        .unwrap_or_else(|| "cm".into());
    let metres = unit_metres(&unit).unwrap_or(0.01);
    let g = values.num("g");
    let cols: Vec<Col> = COLUMNS
        .into_iter()
        .filter(|i| in_walk(values, *i) && (*i == 1 || !values.is(&format!("fluid{i}"), "none")))
        .map(|i| Col {
            fluid: fluid_of(values, &format!("fluid{i}")),
            h: values.num(&format!("h{i}")),
            down: !values.is(&format!("dir{i}"), "up"),
        })
        .collect();
    let walk: Vec<Column> = cols
        .iter()
        .map(|c| Column {
            rho: c.fluid.rho,
            h: c.h * metres,
            down: c.down,
        })
        .collect();
    let dp = pressure_walk(&walk, g);

    // levels: the walk's, from the start at 0, drawn 4.5 cm from the lowest to the highest
    let mut z = vec![0.];
    for c in &cols {
        let last = z[z.len() - 1];
        z.push(last + if c.down { -c.h } else { c.h });
    }
    let k = 4.5 / (max_of(z.iter().copied()) - min_of(z.iter().copied())).max(1e-9);
    let z: Vec<f64> = z.iter().map(|v| v * k).collect();
    // legs: runs of columns going the same way, a tube each, 1.6 cm apart
    let mut leg: Vec<u32> = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        leg.push(if i == 0 {
            0
        } else {
            leg[i - 1] + u32::from(c.down != cols[i - 1].down)
        });
    }
    let x_of = |j: u32| f64::from(j) * 1.6;
    let last_leg = leg[leg.len() - 1];
    let (radius, e) = (0.8, 0.5);
    let mut sc = Sc::new(&look);
    let exam = look == "exam";
    // the tube's pieces in the walk's order, each with its fluid
    let mut pieces: Vec<Piece> = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        let x = x_of(leg[i]);
        if (z[i + 1] - z[i]).abs() > 1e-9 {
            // named on the left, or right of its heights on the last of several tubes
            let last = leg[i] > 0 && leg[i] == last_leg;
            pieces.push(Piece {
                path: format!("{} -- {}", at(P::new(x, z[i])), at(P::new(x, z[i + 1]))),
                fluid: c.fluid.clone(),
                mid: P::new(if last { x + 1.2 } else { x }, (z[i] + z[i + 1]) / 2.),
                side: P::new(if last { 1. } else { -1. }, 0.),
            });
            sc.seg(&[P::new(x, z[i]), P::new(x, z[i + 1])], false);
        }
        if let Some(next) = cols.get(i + 1).filter(|next| next.down != c.down) {
            // a turn: at the bottom of a U the denser fluid fills it, at the top of an inverted U
            // the lighter
            let bottom = c.down;
            let takes_next = if bottom {
                next.fluid.rho > c.fluid.rho
            } else {
                next.fluid.rho < c.fluid.rho
            };
            let fluid = if takes_next {
                next.fluid.clone()
            } else {
                c.fluid.clone()
            };
            let y = z[i + 1];
            let far = if bottom { y - e } else { y + e };
            pieces.push(Piece {
                path: format!(
                    "{} -- {} arc[start angle=180, end angle={}, radius=0.8] -- {}",
                    at(P::new(x, y)),
                    at(P::new(x, far)),
                    if bottom { 360 } else { 0 },
                    at(P::new(x + 2. * radius, y))
                ),
                fluid,
                mid: P::new(x + radius, if bottom { far - radius } else { far + radius }),
                side: P::new(0., if bottom { -1. } else { 1. }),
            });
            sc.seg(&[P::new(x, y), P::new(x, far)], false);
            sc.items.push(ShapeItem::Arc {
                c: P::new(x + radius, far),
                r: radius,
                from: 180.,
                to: if bottom { 360. } else { 0. },
            });
            sc.seg(
                &[P::new(x + 2. * radius, far), P::new(x + 2. * radius, y)],
                false,
            );
            sc.add(format!(
                "% Equal pressures across the {} at this level",
                if bottom { "U" } else { "inverted U" }
            ));
            sc.add(format!(
                "\\draw[dashed, line width=0.3pt] {} -- {};",
                at(P::new(x - 0.35, y)),
                at(P::new(x + 2. * radius + 0.35, y))
            ));
        }
    }
    // an open end: the tube carried on, with air in it, past the fluid's free surface
    let name = |key: &str| label_tex(js_trim(&values.text(key)));
    let ends = [
        End {
            name: name("startName"),
            open: values.is("startEnd", "open"),
            x: x_of(0),
            y: z[0],
            away: if cols[0].down { 1. } else { -1. },
        },
        End {
            name: name("endName"),
            open: values.is("endEnd", "open"),
            x: x_of(last_leg),
            y: z[z.len() - 1],
            away: if cols[cols.len() - 1].down { -1. } else { 1. },
        },
    ];
    let air = fluid("air", f64::NAN);
    for end in ends.iter().filter(|end| end.open) {
        let (from, to) = (P::new(end.x, end.y), P::new(end.x, end.y + end.away * 0.6));
        pieces.push(Piece {
            path: format!("{} -- {}", at(from), at(to)),
            fluid: air.clone(),
            mid: from,
            side: P::new(1., 0.),
        });
        sc.seg(&[from, to], false);
    }
    let whole = pieces
        .iter()
        .map(|p| p.path.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    sc.add("% The tube, then each fluid in it");
    sc.add(format!("\\draw[line width=6pt, line join=round] {whole};"));
    sc.add(format!(
        "\\draw[line width=4.8pt, white, line join=round] {whole};"
    ));
    for p in pieces.iter().filter(|p| p.fluid.id != "air") {
        sc.add(format!(
            "\\draw[line width=4.8pt, {}, line join=round] {};",
            if exam { p.fluid.grey } else { p.fluid.tube },
            p.path
        ));
    }

    // the ends: a pipe's point in a circle, or open with the free surface marked
    sc.add("% The ends");
    for end in &ends {
        if end.open {
            sc.surface(P::new(end.x - 0.34, end.y));
            sc.label(
                P::new(end.x, end.y + end.away * 0.6),
                "Open",
                P::new(0., end.away),
                false,
                None,
            );
        } else {
            sc.add(format!(
                "\\node[draw, circle, fill=white, inner sep=1pt, minimum size=0.45cm] at {} {{{}}};",
                at(P::new(end.x, end.y)),
                end.name
            ));
            sc.items.push(ShapeItem::Dot {
                at: P::new(end.x, end.y),
                r: 0.23,
            });
        }
    }
    // each column's height beside it
    sc.add("% Heights");
    for (i, c) in cols.iter().enumerate() {
        let x = x_of(leg[i]);
        sc.dimension(
            P::new(x + 0.12, z[i]),
            P::new(x + 0.12, z[i + 1]),
            P::new(0.28, 0.),
            &si.qty(&fmt_to(c.h, 4), &unit),
        );
    }
    // each fluid named once, beside its first piece
    let mut named: Vec<&str> = Vec::new();
    for p in &pieces {
        if p.fluid.id == "air" || named.contains(&p.fluid.label.as_str()) {
            continue;
        }
        named.push(&p.fluid.label);
        sc.label(
            P::new(p.mid.x + p.side.x * 0.15, p.mid.y + p.side.y * 0.15),
            &p.fluid.label,
            p.side,
            false,
            None,
        );
    }

    let bare = |name: &str| {
        let bare = name.replace('$', "");
        if bare.is_empty() {
            "?".to_owned()
        } else {
            bare
        }
    };
    let [start, end] = &ends;
    let patm = values.num("patm") * 1000.;
    let write = |pa: f64| {
        let (value, unit) = pressure(pa);
        si.qty(&value, unit)
    };
    let mut lines: Vec<String> = Vec::new();
    let mut gauge = |name: &str, pa: f64| {
        lines.push(format!("$P_{{{}}} = $ {} (gauge)", bare(name), write(pa)));
        if patm > 0. {
            lines.push(format!(
                "$P_{{{}}} = $ {} (absolute)",
                bare(name),
                write(pa + patm)
            ));
        }
    };
    if start.open && !end.open {
        gauge(&end.name, dp);
    } else if end.open && !start.open {
        gauge(&start.name, -dp);
    } else if start.open && end.open && dp.abs() > 1e-6 {
        // both ends are at the air's pressure, whatever the heights come to
        lines.push(format!(
            "Both ends are open, but the columns differ by {}: check the heights",
            write(dp.abs())
        ));
    } else {
        lines.push(format!(
            "$P_{{{}}} - P_{{{}}} = $ {}",
            bare(&end.name),
            bare(&start.name),
            write(dp)
        ));
    }
    let xs = || leg.iter().map(|j| x_of(*j));
    if values.on("results") {
        results(&mut sc, (min_of(xs()) + max_of(xs())) / 2., &lines);
    }
    let comments = [
        format!(
            "Manometer: from {} {} to {}",
            bare(&start.name),
            cols.iter()
                .map(|c| format!(
                    "{} {} {unit} of {}",
                    if c.down { "down" } else { "up" },
                    fmt(c.h),
                    c.fluid.label
                ))
                .collect::<Vec<_>>()
                .join(", "),
            bare(&end.name)
        ),
        format!(
            "P_{} - P_{} = {} Pa",
            bare(&end.name),
            bare(&start.name),
            fmt_to(dp, 6)
        ),
    ];
    picture_of(&sc, &comments, si.used())
}

fn column_fields(i: usize) -> Vec<FormField> {
    let shown = move |v: &Values| in_walk(v, i);
    let named = move |v: &Values| shown(v) && (i == 1 || !v.is(&format!("fluid{i}"), "none"));
    let mut fields = fluid_fields(
        &format!("fluid{i}"),
        "Column {i}",
        Some(Arc::new(shown)),
        i > 1,
    );
    fields[0].args.push(("i", i.to_string()));
    fields.push(FormField::number(&format!("h{i}"), "Height", "", 0., 1e6).shown(named));
    fields.push(
        FormField::choice(
            &format!("dir{i}"),
            "Going",
            &[("down", "Down (adds ρgh)"), ("up", "Up (takes ρgh away)")],
        )
        .shown(named),
    );
    fields
}

pub(crate) fn preset() -> Preset {
    let end = [
        ("point", "A point in a pipe or tank"),
        ("open", "Open to the atmosphere"),
    ];
    let mut fields = vec![
        FormField::choice(
            "unit",
            "Heights in",
            &[("m", "m"), ("cm", "cm"), ("mm", "mm")],
        ),
        FormField::text("startName", "Start"),
        FormField::choice("startEnd", "Start is", &end),
    ];
    fields.extend(COLUMNS.into_iter().flat_map(column_fields));
    fields.extend([
        FormField::text("endName", "End"),
        FormField::choice("endEnd", "End is", &end),
        FormField::number("patm", "Atmospheric pressure", "kPa", 0., 1000.),
        FormField::number("g", "g", "m/s²", 0.1, 100.),
        look_field(),
        results_field(),
    ]);
    Preset {
        id: "manometer",
        label: "Manometer",
        fields,
        // Lecture 4, Example 7: from B in oil (RD 0.8) down 13 cm, mercury down 8 cm, then up
        // 31 cm of oil (RD 0.7) to A
        values: own(json!({
            "unit": "cm",
            "startName": "$B$",
            "startEnd": "point",
            "fluid1": "oil", "fluid1RD": 0.8, "h1": 13, "dir1": "down",
            "fluid2": "mercury", "fluid2RD": 0, "h2": 8, "dir2": "down",
            "fluid3": "oil", "fluid3RD": 0.7, "h3": 31, "dir3": "up",
            "fluid4": "none", "fluid4RD": 0, "h4": 10, "dir4": "up",
            "endName": "$A$",
            "endEnd": "point",
            "patm": 0,
            "g": G,
            "look": "colour",
            "results": true
        })),
        conventions: &["siUnits"],
        version5: true,
        draw: manometer_drawing,
    }
}
