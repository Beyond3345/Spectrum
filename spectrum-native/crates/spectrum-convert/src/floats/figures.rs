//! LaTeX figures: one image, a TikZ diagram, or several images in one figure.

use super::tables::escape_cell;
use super::{
    FigureAlign, FigureLabels, FigureLayout, FigureOptions, FigureSet, FigureSize, SizeMode,
};
use crate::js::{fixed, one_line, trim};

/// 1 → `\linewidth`, 0.75 → `0.75\linewidth`
pub fn width_arg(fraction: f64) -> String {
    if fraction >= 1.0 {
        "\\linewidth".into()
    } else {
        format!("{}\\linewidth", fixed(fraction, 2))
    }
}

/// The chosen letters in LaTeX's usual order (`!htbp`), or H on its own. A float across both columns (`figure*`,
/// `table*`) only goes at the top of a page or on a page of floats, so it keeps just !, t and p.
pub fn placement_of(letters: &str, span: bool) -> String {
    if letters.contains('H') {
        return if span { String::new() } else { "H".into() };
    }
    let order = if span { "!tp" } else { "!htbp" };
    order.chars().filter(|c| letters.contains(*c)).collect()
}

pub(super) fn placed(placement: &str) -> String {
    if placement.is_empty() {
        String::new()
    } else {
        format!("[{placement}]")
    }
}

/// A caption's LaTeX: escaped text, or LaTeX already (the converter's markup), on one line either way.
pub(super) fn latex_text(text: &str, markup: bool) -> String {
    if markup {
        one_line(text)
    } else {
        escape_cell(&one_line(text))
    }
}

/// A typed label without what LaTeX or cleveref can't have in one.
pub(super) fn latex_label(label: &str) -> String {
    label.replace(['%', '#', '\\', '{', '}', '~', '^', '&', '$', ','], "-")
}

/// A picture's path in `\includegraphics`, where a % would start a comment and a # a parameter.
pub(crate) fn graphics_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        match c {
            '%' => out.push_str("\\csname @percentchar\\endcsname "),
            '#' => out.push_str("\\csname c_hash_str\\endcsname "),
            // the space after a command's name is no part of the path
            ' ' if out.ends_with(' ') => out.push_str("\\space "),
            _ => out.push(c),
        }
    }
    out
}

/// The path [`graphics_path`] wrote.
pub(crate) fn plain_path(written: &str) -> String {
    written
        .replace("\\csname @percentchar\\endcsname ", "%")
        .replace("\\csname c_hash_str\\endcsname ", "#")
        .replace("\\space ", " ")
}

pub(super) fn label_line(label: &str, indent: &str) -> Vec<String> {
    let label = trim(label);
    if label.is_empty() {
        Vec::new()
    } else {
        vec![format!("{indent}\\label{{{}}}", latex_label(label))]
    }
}

/// mm as LaTeX writes them: 60mm, 12.5mm
pub(super) fn mm(n: f64) -> String {
    let n = if n.is_nan() { 0.0 } else { n };
    format!("{}mm", fixed(n, 1))
}

/// `+x || fallback`: 0 and NaN take the fallback.
pub(super) fn or(x: f64, fallback: f64) -> f64 {
    if x == 0.0 || x.is_nan() { fallback } else { x }
}

/// `\includegraphics`' options for a size; a share of the line is of `\linewidth`, which in a panel is the
/// panel's width. single: one image on its own, kept within the page's height.
pub fn graphics_options(size: &FigureSize, single: bool) -> String {
    let options = match size.mode {
        SizeMode::Width => format!("width={}", mm(size.width)),
        SizeMode::Height => format!("height={}", mm(size.height)),
        SizeMode::Box => format!(
            "width={},height={},keepaspectratio",
            mm(size.width),
            mm(size.height)
        ),
        SizeMode::Scale => format!("scale={}", fixed(or(size.scale, 1.0), 2)),
        // a tall image (a phone screenshot) at the chosen width would run off the page, which [H] can't help
        SizeMode::Line => format!(
            "width={}{}",
            width_arg(size.fraction),
            if single {
                ",height=0.8\\textheight,keepaspectratio"
            } else {
                ""
            }
        ),
    };
    match size.trim {
        Some(t) if t.iter().any(|n| *n > 0.0) => {
            format!(
                "{options},trim={} {} {} {},clip",
                mm(t[0]),
                mm(t[1]),
                mm(t[2]),
                mm(t[3])
            )
        }
        _ => options,
    }
}

/// A panel's width as a share of the line, for n side by side with a small gap between: 0.48 for two, 0.31 for three.
#[allow(clippy::cast_precision_loss, reason = "a handful of panels")]
pub fn panel_width(n: usize) -> f64 {
    let n = n.max(1) as f64;
    (((1.0 - 0.03 * (n - 1.0)) / n) * 100.0).floor() / 100.0
}

/// How many panels go in a row.
pub(super) fn per_row(f: &FigureSet) -> usize {
    match f.layout {
        FigureLayout::Row => f.panels.len(),
        FigureLayout::Grid => f.columns.min(f.panels.len()).max(1),
    }
}

/// Several images in one figure. Sub-figures use subcaption's subfigure; separate figures and an uncaptioned set use
/// a minipage each. A panel lines up on its first line, which for an image is its bottom edge, so top alignment
/// starts the image with a zero-height line (`\vtop` with `\vskip0pt`) and centre uses `[c]`.
pub fn figure_set_latex(f: &FigureSet) -> String {
    let n = per_row(f);
    let env = if f.labels == FigureLabels::Sub {
        "subfigure"
    } else {
        "minipage"
    };
    let pos = if f.align == FigureAlign::Centre {
        "c"
    } else {
        "t"
    };
    let graphic = |path: &str| {
        let image = format!(
            "\\includegraphics[{}]{{{}}}",
            graphics_options(&f.size, false),
            graphics_path(path)
        );
        if f.align == FigureAlign::Top {
            format!("\\vtop{{\\vskip0pt\\hbox{{{image}}}}}")
        } else {
            image
        }
    };
    let mut lines = Vec::new();
    for (i, panel) in f.panels.iter().enumerate() {
        lines.push(format!(
            "\\begin{{{env}}}[{pos}]{{{}}}",
            width_arg(panel_width(n))
        ));
        lines.push("    \\centering".into());
        lines.push(format!("    {}", graphic(&panel.path)));
        if f.labels != FigureLabels::None {
            lines.push(format!(
                "    \\caption{{{}}}",
                latex_text(&panel.caption, f.markup)
            ));
            lines.extend(label_line(&panel.label, "    "));
        }
        // between panels in a row a stretch of space, and at the end of a row a new line with a little space
        let after = if i == f.panels.len() - 1 {
            ""
        } else if (i + 1) % n == 0 {
            "\n\\par\\medskip"
        } else {
            "\\hfill"
        };
        lines.push(format!("\\end{{{env}}}{after}"));
    }
    let body = lines.join("\n");
    let mut main = Vec::new();
    if f.labels != FigureLabels::Separate {
        main.push(format!("\\caption{{{}}}", latex_text(&f.caption, f.markup)));
        main.extend(label_line(&f.label, ""));
    }
    let star = if f.span { "*" } else { "" };
    let mut out = vec![
        format!(
            "\\begin{{figure{star}}}{}",
            placed(&placement_of(&f.placement, f.span))
        ),
        "    \\centering".into(),
    ];
    // no panels is one empty line, as ''.split('\n') is ['']
    out.extend(body.split('\n').map(|line| format!("    {line}")));
    out.extend(main.iter().map(|line| format!("    {line}")));
    out.push(format!("\\end{{figure{star}}}"));
    out.join("\n")
}

fn figure_float(o: &FigureOptions, body: &str) -> String {
    let star = if o.span { "*" } else { "" };
    let mut out = vec![
        format!(
            "\\begin{{figure{star}}}{}",
            placed(&placement_of(&o.placement, o.span))
        ),
        "    \\centering".into(),
        format!("    {body}"),
        format!("    \\caption{{{}}}", latex_text(&o.caption, o.markup)),
    ];
    out.extend(label_line(&o.label, "    "));
    out.push(format!("\\end{{figure{star}}}"));
    out.join("\n")
}

/// One image in a figure float, no taller than the page when sized as a share of the line.
pub fn figure_latex(o: &FigureOptions) -> String {
    let fallback = FigureSize {
        mode: SizeMode::Line,
        fraction: o.width.unwrap_or(1.0),
        scale: 1.0,
        ..FigureSize::default()
    };
    let size = o.size.as_ref().unwrap_or(&fallback);
    figure_float(
        o,
        &format!(
            "\\includegraphics[{}]{{{}}}",
            graphics_options(size, true),
            graphics_path(&o.path)
        ),
    )
}

/// A TikZ diagram (diagrams/name.tex, a standalone document) through `\includestandalone`, so its labels take the
/// document's fonts: at its own size when width is `None` (scaling a circuit scales its lines and text too).
pub fn diagram_latex(o: &FigureOptions) -> String {
    let options = o
        .width
        .map(|w| format!("[width={}]", width_arg(w)))
        .unwrap_or_default();
    let path = strip_tex(&o.path);
    figure_float(o, &format!("\\includestandalone{options}{{{path}}}"))
}

/// `path.replace(/\.tex$/i, '')`
fn strip_tex(path: &str) -> &str {
    let cut = path.len().saturating_sub(4);
    match path.get(cut..) {
        Some(end) if end.eq_ignore_ascii_case(".tex") => &path[..cut],
        _ => path,
    }
}

/// A TikZ diagram as the PDF its preview compiled (diagrams/name.pdf), for one whose packages clash with the
/// document's. At its own size when width is `None`.
pub fn diagram_image_latex(o: &FigureOptions) -> String {
    let options = o
        .width
        .map(|w| format!("[width={}]", width_arg(w)))
        .unwrap_or_default();
    figure_float(
        o,
        &format!("\\includegraphics{options}{{{}}}", graphics_path(&o.path)),
    )
}
