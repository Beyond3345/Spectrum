//! A form's figure on the canvas: the TikZ its preset writes, read back. The presets write a
//! small, regular TikZ (`\draw`, `\fill`, `\filldraw` and `\node` with `--`, `cycle`, `circle`,
//! `ellipse`, `arc`, a `plot` for a hyperbola and a parabola, and `\foreach` for an axis's
//! numbers), so one reader draws every preset, and a preset added later draws without canvas code
//! of its own. What the reader doesn't know it leaves out: the compiled preview is the figure.
//! ponytail: an exam paper's dashed water (a clipped `\foreach`) isn't drawn; add clipping to the
//! scene when a canvas needs it.

use crate::scene::{Dash, Item, Paint, Pt, Rect, Scene, Shape, Stroke};
use crate::studios::kit::labels::{Anchor, Label, text_box};
use crate::studios::kit::{P, colour_paint, is_colour};
use crate::units::units_as_text;
use std::f64::consts::PI;

/// Pixels a TeX point at 100 %, with the grid's 40 px a centimetre.
const PX_PER_PT: f32 = 1.41;

#[allow(
    clippy::cast_possible_truncation,
    reason = "centimetres on a page, far inside f32"
)]
fn pt(p: P) -> Pt {
    Pt::new(p.x as f32, -p.y as f32)
}

/// The text up to the bracket that closes the one it starts with, and what follows.
fn balanced(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (ix, c) in text.char_indices() {
        match c {
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some((&text[1..ix], &text[ix + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// Options between commas that aren't inside brackets.
fn split_options(options: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0usize, 0);
    for (ix, c) in options.char_indices() {
        match c {
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(options[start..ix].trim());
                start = ix + 1;
            }
            _ => {}
        }
    }
    out.push(options[start..].trim());
    out.retain(|o| !o.is_empty());
    out
}

fn paint(colour: &str) -> Paint {
    match colour {
        "black" => Paint::Ink,
        "white" => Paint::Paper,
        other => colour_paint(other),
    }
}

/// What a command's options say of how it is drawn.
#[derive(Default)]
struct Look {
    colour: Option<Paint>,
    fill: Option<Paint>,
    width: Option<f32>,
    dashed: bool,
    heads: (bool, bool),
    /// `rotate around={deg:(x,y)}`, or `rotate` with `shift`.
    turn: f64,
    about: P,
    shift: P,
    domain: f64,
    anchor: Option<Anchor>,
    small: bool,
    ringed: bool,
}

fn point(text: &str) -> Option<P> {
    let inner = text.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (x, y) = inner.split_once(',')?;
    Some(P::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

fn look_of(options: &str) -> Look {
    let mut look = Look::default();
    for option in split_options(options) {
        // an arrow: ->, <->, -{Stealth[length=2.6mm]}
        if option.starts_with(['-', '<']) {
            look.heads = (option.starts_with('<'), !option.ends_with('-'));
            continue;
        }
        let (key, value) = option
            .split_once('=')
            .map_or((option, ""), |(k, v)| (k.trim(), v.trim()));
        match key {
            _ if value.is_empty() && is_colour(key) => look.colour = Some(paint(key)),
            "color" | "draw" if is_colour(value) => look.colour = Some(paint(value)),
            "fill" if value.is_empty() => look.fill = Some(Paint::Ink),
            "fill" => look.fill = Some(paint(value)),
            "pattern" => look.fill = Some(colour_paint("black!15")),
            "line width" => {
                look.width = value.strip_suffix("pt").and_then(|w| w.parse().ok());
            }
            "very thin" => look.width = Some(0.2),
            "thin" => look.width = Some(0.4),
            "thick" => look.width = Some(0.8),
            "very thick" => look.width = Some(1.2),
            "dashed" | "dash pattern" => look.dashed = true,
            "rotate" => look.turn = value.parse().unwrap_or(0.),
            "rotate around" => {
                let inner = value.trim_start_matches('{').trim_end_matches('}');
                if let Some((degrees, about)) = inner.split_once(':') {
                    look.turn = degrees.parse().unwrap_or(0.);
                    look.about = point(about).unwrap_or_default();
                }
            }
            "shift" => {
                look.shift =
                    point(value.trim_start_matches('{').trim_end_matches('}')).unwrap_or_default();
            }
            "domain" => {
                look.domain = value
                    .split_once(':')
                    .and_then(|(_, to)| to.parse().ok())
                    .unwrap_or(0.);
            }
            "anchor" => look.anchor = Anchor::from_name(value),
            "font" => look.small = value.contains("scriptsize"),
            "circle" => look.ringed = true,
            _ => {}
        }
    }
    look
}

impl Look {
    fn stroke(&self) -> Stroke {
        Stroke {
            paint: self.colour.unwrap_or(Paint::Ink),
            width: (self.width.unwrap_or(0.4) * PX_PER_PT).max(1.),
            dash: if self.dashed {
                Dash::Dashed
            } else {
                Dash::Solid
            },
        }
    }
}

/// A label's TeX as the canvas shows it.
fn shown(tex: &str) -> String {
    const NAMES: [(&str, &str); 14] = [
        ("\\sigma", "σ"),
        ("\\tau", "τ"),
        ("\\theta", "θ"),
        ("\\lambda", "λ"),
        ("\\rho", "ρ"),
        ("\\Delta", "Δ"),
        ("\\pm", "±"),
        ("\\le", "≤"),
        ("^\\circ", "°"),
        ("\\,", " "),
        ("\\%", "%"),
        ("^2", "²"),
        (";\\\\ ", "\n"),
        ("\\\\", "\n"),
    ];
    let mut text = units_as_text(tex);
    for (name, with) in NAMES {
        text = text.replace(name, with);
    }
    // \frac{a}{b} reads a/b; every other command leaves its name (\mathbf{e} is e, \max is max)
    text = text.replace("\\frac", "").replace("}{", "/");
    for font in ["\\mathrm", "\\mathbf", "\\text"] {
        text = text.replace(font, "");
    }
    text.chars()
        .filter(|c| !matches!(c, '$' | '{' | '}' | '_' | '^' | '\\'))
        .collect()
}

#[derive(Default)]
struct Reader {
    shapes: Vec<Shape>,
    seen: Vec<Pt>,
}

impl Reader {
    fn see(&mut self, points: impl IntoIterator<Item = P>) {
        self.seen.extend(points.into_iter().map(pt));
    }

    fn text(&mut self, at: P, tex: &str, look: &Look) {
        let text = shown(tex);
        if text.trim().is_empty() {
            return;
        }
        let lines: Vec<&str> = text.split('\n').collect();
        let longest = lines
            .iter()
            .max_by_key(|line| line.chars().count())
            .copied()
            .unwrap_or_default();
        let anchor = look.anchor.unwrap_or(Anchor::Center);
        // the box of its longest line as the labels measure one, taller by its other lines
        let measured = text_box(&Label {
            at,
            tex: longest.to_owned(),
            anchor,
            around: None,
            optional: false,
        });
        #[allow(clippy::cast_precision_loss, reason = "a few lines")]
        let more = (lines.len() - 1) as f64 * 0.42;
        let (y0, y1) = match anchor {
            Anchor::North | Anchor::NorthEast | Anchor::NorthWest => {
                (measured.y0 - more, measured.y1)
            }
            Anchor::South | Anchor::SouthEast | Anchor::SouthWest => {
                (measured.y0, measured.y1 + more)
            }
            _ => (measured.y0 - more / 2., measured.y1 + more / 2.),
        };
        let centre = P::new((measured.x0 + measured.x1) / 2., (y0 + y1) / 2.);
        if look.ringed {
            let r = 0.225;
            self.shapes.push(Shape::Ellipse {
                rect: ring(centre, r, r),
                fill: Some(look.fill.unwrap_or(Paint::Paper)),
                stroke: Some(look.stroke()),
            });
        }
        self.see([P::new(measured.x0, y0), P::new(measured.x1, y1)]);
        self.shapes.push(Shape::Text {
            at: pt(centre),
            text,
            size: if look.small { 10. } else { 11. },
            paint: look.colour.unwrap_or(Paint::Ink),
            backed: look.fill == Some(Paint::Paper) && !look.ringed,
        });
    }

    /// One stretch of a path: open with its arrowheads, or an outline with its fill.
    fn stretch(&mut self, points: Vec<P>, closed: bool, look: &Look, stroked: bool) {
        if points.len() < 2 {
            return;
        }
        self.see(points.iter().copied());
        let points: Vec<Pt> = points.into_iter().map(pt).collect();
        let stroke = stroked.then(|| look.stroke());
        if closed || look.fill.is_some() {
            self.shapes.push(Shape::Polygon {
                points,
                fill: look.fill,
                stroke,
            });
        } else if let Some(stroke) = stroke {
            self.shapes.push(Shape::Line {
                points,
                stroke,
                heads: look.heads,
            });
        }
    }

    fn round(&mut self, c: P, rx: f64, ry: f64, look: &Look, stroked: bool) {
        self.see([P::new(c.x - rx, c.y - ry), P::new(c.x + rx, c.y + ry)]);
        let stroke = stroked.then(|| look.stroke());
        if look.turn == 0. {
            self.shapes.push(Shape::Ellipse {
                rect: ring(c, rx, ry),
                fill: look.fill,
                stroke,
            });
            return;
        }
        // an ellipse turned about a point: its outline, turned
        let t = look.turn * PI / 180.;
        let points = (0..72)
            .map(|i| {
                let a = f64::from(i) * PI / 36.;
                let (x, y) = (
                    c.x + rx * a.cos() - look.about.x,
                    c.y + ry * a.sin() - look.about.y,
                );
                pt(P::new(
                    look.about.x + x * t.cos() - y * t.sin(),
                    look.about.y + x * t.sin() + y * t.cos(),
                ))
            })
            .collect();
        self.shapes.push(Shape::Polygon {
            points,
            fill: look.fill,
            stroke,
        });
    }

    /// `plot ({±A*cosh(\t)},{B*sinh(\t)})` and `plot ({\t*\t/D},{\t})`, turned and shifted.
    fn plot(&mut self, expression: &str, look: &Look) -> Option<()> {
        let (x, y) = expression
            .trim()
            .strip_prefix("({")?
            .strip_suffix("})")?
            .split_once("},{")?;
        let curve: Box<dyn Fn(f64) -> P> = if let Some(a) = x.strip_suffix("*cosh(\\t)") {
            let (a, b): (f64, f64) = (a.parse().ok()?, y.strip_suffix("*sinh(\\t)")?.parse().ok()?);
            Box::new(move |t| P::new(a * t.cosh(), b * t.sinh()))
        } else {
            let d: f64 = x.strip_prefix("\\t*\\t/")?.parse().ok()?;
            Box::new(move |t| P::new(t * t / d, t))
        };
        let turn = look.turn * PI / 180.;
        let points = (0..=40)
            .map(|i| {
                let p = curve((f64::from(i) / 20. - 1.) * look.domain);
                P::new(
                    look.shift.x + p.x * turn.cos() - p.y * turn.sin(),
                    look.shift.y + p.x * turn.sin() + p.y * turn.cos(),
                )
            })
            .collect();
        self.stretch(points, false, look, true);
        Some(())
    }

    /// A `\draw`, `\fill` or `\filldraw` path. `None`: something in it isn't read, and the whole
    /// command is left out.
    fn path(&mut self, mut rest: &str, look: &Look, stroked: bool) -> Option<()> {
        let mut stretches: Vec<(Vec<P>, bool)> = Vec::new();
        let mut rounds: Vec<(P, f64, f64)> = Vec::new();
        let mut texts: Vec<(P, String, Look)> = Vec::new();
        let (mut joined, mut last) = (false, P::default());
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            if rest.starts_with('(') {
                let (inner, after) = balanced(rest)?;
                last = point(&format!("({inner})"))?;
                match stretches.last_mut().filter(|_| joined) {
                    Some((points, _)) => points.push(last),
                    None => stretches.push((vec![last], false)),
                }
                (rest, joined) = (after, false);
            } else if let Some(after) = rest.strip_prefix("--") {
                (rest, joined) = (after, true);
            } else if let Some(after) = rest.strip_prefix("cycle") {
                stretches.last_mut()?.1 = true;
                (rest, joined) = (after, false);
            } else if let Some(after) = rest.strip_prefix("circle") {
                let (inner, after) = balanced(after.trim_start())?;
                let r = inner.trim_start_matches("radius=").parse().ok()?;
                rounds.push((last, r, r));
                stretches.pop_if(|(points, _)| points.len() == 1);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("ellipse") {
                let (inner, after) = balanced(after.trim_start())?;
                let (rx, ry) = inner.split_once(',')?;
                rounds.push((
                    last,
                    rx.trim().strip_prefix("x radius=")?.parse().ok()?,
                    ry.trim().strip_prefix("y radius=")?.parse().ok()?,
                ));
                stretches.pop_if(|(points, _)| points.len() == 1);
                rest = after;
            } else if let Some(after) = rest.strip_prefix("arc") {
                let (inner, after) = balanced(after.trim_start())?;
                let mut numbers = split_options(inner)
                    .into_iter()
                    .filter_map(|o| o.split_once('=')?.1.trim().parse::<f64>().ok());
                let (from, to, r) = (numbers.next()?, numbers.next()?, numbers.next()?);
                let centre = P::new(
                    last.x - r * (from * PI / 180.).cos(),
                    last.y - r * (from * PI / 180.).sin(),
                );
                let points = &mut stretches.last_mut()?.0;
                for i in 1..=16 {
                    let a = (from + (to - from) * f64::from(i) / 16.) * PI / 180.;
                    last = P::new(centre.x + r * a.cos(), centre.y + r * a.sin());
                    points.push(last);
                }
                rest = after;
            } else if let Some(after) = rest.strip_prefix("rectangle") {
                let (inner, after) = balanced(after.trim_start())?;
                let far = point(&format!("({inner})"))?;
                let start = last;
                let points = &mut stretches.last_mut()?.0;
                points.push(P::new(far.x, start.y));
                points.push(far);
                points.push(P::new(start.x, far.y));
                stretches.last_mut()?.1 = true;
                last = far;
                rest = after;
            } else {
                let after = rest.strip_prefix("node")?.trim_start();
                let (options, after) = if after.starts_with('[') {
                    balanced(after)?
                } else {
                    ("", after)
                };
                let (tex, after) = balanced(after.trim_start())?;
                texts.push((last, tex.to_owned(), look_of(options)));
                rest = after;
            }
        }
        for (points, closed) in stretches {
            self.stretch(points, closed, look, stroked);
        }
        for (c, rx, ry) in rounds {
            self.round(c, rx, ry, look, stroked);
        }
        for (at, tex, node) in texts {
            self.text(at, &tex, &node);
        }
        Some(())
    }

    fn command(&mut self, line: &str) -> Option<()> {
        let line = line.trim().strip_suffix(';')?;
        let (name, rest) = ["\\filldraw", "\\draw", "\\fill", "\\node"]
            .iter()
            .find_map(|name| Some((*name, line.strip_prefix(name)?)))?;
        let (options, rest) = if rest.starts_with('[') {
            balanced(rest)?
        } else {
            ("", rest)
        };
        let mut look = look_of(options);
        if name == "\\node" {
            let (at, tex) = rest
                .trim()
                .strip_prefix("at")?
                .trim_start()
                .split_once(')')?;
            let (tex, _) = balanced(tex.trim_start())?;
            self.text(point(&format!("{at})"))?, tex, &look);
            return Some(());
        }
        if name == "\\fill" {
            // a fill's colour is its bare option
            look.fill = Some(look.fill.or(look.colour).unwrap_or(Paint::Ink));
        }
        if let Some((_, expression)) = rest.split_once("plot ") {
            return self.plot(expression, &look);
        }
        self.path(rest, &look, name != "\\fill")
    }

    /// `\foreach \x/\n in {1/a, 2/b} …`: the command once for each pair.
    fn foreach(&mut self, line: &str) -> Option<()> {
        let (names, rest) = line.strip_prefix("\\foreach ")?.split_once(" in ")?;
        let (list, body) = balanced(rest)?;
        let names: Vec<&str> = names.split('/').collect();
        // a run of values (1,2,...,9) is an exam paper's dashes, which need their clip
        if list.contains("...") {
            return None;
        }
        for item in list.split(',') {
            let values: Vec<&str> = item.trim().split('/').collect();
            if values.len() != names.len() {
                return None;
            }
            let mut command = body.trim().to_owned();
            for (name, value) in names.iter().zip(values) {
                command = with_value(&command, name, value);
            }
            self.command(&command);
        }
        Some(())
    }
}

/// A loop's variable given its value, wherever it stands alone (`\n`, not the start of `\node`).
fn with_value(command: &str, name: &str, value: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let mut rest = command;
    while let Some(at) = rest.find(name) {
        let after = &rest[at + name.len()..];
        out.push_str(&rest[..at]);
        let word = after.starts_with(|c: char| c.is_ascii_alphabetic());
        out.push_str(if word { name } else { value });
        rest = after;
    }
    out + rest
}

fn ring(c: P, rx: f64, ry: f64) -> Rect {
    let (corner, far) = (
        pt(P::new(c.x - rx, c.y + ry)),
        pt(P::new(c.x + rx, c.y - ry)),
    );
    Rect::new(corner.x, corner.y, far.x - corner.x, far.y - corner.y)
}

/// The figure a form's code draws, as one item on the canvas.
pub(super) fn scene(body: &str) -> Scene {
    let mut reader = Reader::default();
    for line in body.lines() {
        if line.starts_with("\\foreach") {
            reader.foreach(line);
        } else {
            reader.command(line);
        }
    }
    let Some(bounds) = Rect::around(&reader.seen) else {
        return Scene::default();
    };
    Scene {
        items: vec![Item {
            id: "figure".into(),
            bounds,
            shapes: reader.shapes,
            ports: Vec::new(),
            handles: Vec::new(),
            line: false,
        }],
    }
}
