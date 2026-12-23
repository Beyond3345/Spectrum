//! Figures and grids: an image, a table, a listing, pseudocode, sub-figures, a composer diagram or
//! a drawing in Typst; a grid of separate figures, a CV-style line, or a plain grid as a tabular.

use std::sync::LazyLock;

use regex::Regex;

use super::algorithm::algorithm_record;
use super::constructs::{align_of, body_of, filled, split_at};
use super::embedded::{drawn, drawn_note};
use super::emit::{PieceOf, label_after, line_piece, piece};
use super::jsre::re;
use super::state::{Ctx, Figure, Kind, Layout, Panel, Picture, State, rooted, typst_path};
use super::tables::{Float, table_record};
use super::values::{columns, written_out};
use crate::floats::{FigureAlign, FigureSize, SizeMode};
use crate::js::{is_space, trim};
use crate::typst_read::{
    Call, Node, SyntaxKind, call_of, find_all, markup_of, parse_typst, significant, string_of,
};

/// The listings language of a Typst raw block's, or "" when listings has none.
fn listings_language(lang: &str) -> &'static str {
    match lang {
        "python" | "py" => "Python",
        "c" => "C",
        "cpp" | "c++" => "C++",
        "java" => "Java",
        "matlab" => "Matlab",
        "bash" | "sh" => "bash",
        "sql" => "SQL",
        "html" => "HTML",
        "latex" | "tex" => "TeX",
        "r" => "R",
        "go" => "Go",
        "ruby" => "Ruby",
        "haskell" => "Haskell",
        "fortran" => "Fortran",
        "perl" => "Perl",
        "php" => "PHP",
        "csharp" | "cs" | "c#" => "{[Sharp]C}",
        "xml" => "XML",
        // listings stops at a language it hasn't got: JavaScript, Rust, JSON, YAML, Typst
        _ => "",
    }
}

static SCALE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d+(?:\.\d+)?)%$"));
static LENGTH_MM: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d*\.?\d+)(mm|cm|in|pt)$"));
fn number(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

/// A Typst length in mm, or None.
fn mm(value: Option<&str>) -> Option<f64> {
    let m = LENGTH_MM.captures(value?)?;
    let per = match &m[2] {
        "mm" => 1.0,
        "cm" => 10.0,
        "in" => 25.4,
        _ => 0.3528,
    };
    Some(number(&m[1]) * per)
}

/// The path, from the project's folder, of a Typst image call in the file `from`, and its size as
/// the table tool's `FigureSize`; or None.
fn image_of(node: Option<&Node>, from: &str) -> Option<(String, Option<FigureSize>)> {
    let outer = call_of(node);
    let scaled = outer
        .as_ref()
        .filter(|o| {
            o.name.as_deref() == Some("scale") && o.named("reflow").map(Node::text) == Some("true")
        })
        .and_then(|o| {
            let share = SCALE.captures(o.positional(0).map_or("", Node::text))?;
            Some((number(&share[1]), o.positional(1)))
        });
    let call = call_of(scaled.map_or(node, |(_, image)| image))
        .filter(|c| c.name.as_deref() == Some("image"))?;
    let path = string_of(call.positional(0)).filter(|p| !p.is_empty())?;
    let width = call.named("width").map(Node::text);
    let height = call.named("height").map(Node::text);
    let base = FigureSize {
        mode: SizeMode::Line,
        fraction: 1.0,
        width: 0.0,
        height: 0.0,
        scale: 1.0,
        trim: None,
    };
    let size = if let Some((share, _)) = scaled {
        Some(FigureSize {
            mode: SizeMode::Scale,
            scale: share / 100.0,
            ..base
        })
    } else if let Some(share) = width.and_then(|w| w.strip_suffix('%')) {
        Some(FigureSize {
            mode: SizeMode::Line,
            fraction: number(share) / 100.0,
            ..base
        })
    } else {
        match (mm(width), mm(height)) {
            (Some(width), Some(height)) => Some(FigureSize {
                mode: SizeMode::Box,
                width,
                height,
                ..base
            }),
            (Some(width), None) => Some(FigureSize {
                mode: SizeMode::Width,
                width,
                ..base
            }),
            (None, Some(height)) => Some(FigureSize {
                mode: SizeMode::Height,
                height,
                ..base
            }),
            (None, None) => None,
        }
    };
    Some((typst_path(&path, from), size))
}

/// The panels made with name (subfigure or figure) in a grid's cell: each one's path, caption and
/// label.
fn panels_of(holder: Option<&Node>, name: &str, st: &mut State, ctx: &mut Ctx) -> Vec<Panel> {
    let nodes: &[Node] = markup_of(holder).map_or(&[], |m| &m.children);
    let mut out = Vec::new();
    for (k, n) in nodes.iter().enumerate() {
        if !n.is(SyntaxKind::Hash) {
            continue;
        }
        let Some(call) = call_of(nodes.get(k + 1)).filter(|c| c.name.as_deref() == Some(name))
        else {
            continue;
        };
        let path = image_of(call.positional(0), &st.file).map(|(path, _)| path);
        let caption = call
            .named("caption")
            .map(|c| line_piece(st, ctx, PieceOf::Node(c)));
        out.push(Panel {
            path: path.unwrap_or_default(),
            caption,
            label: label_after(nodes, k + 2).0.unwrap_or_default(),
        });
    }
    out
}

/// A raw text's language and its code, trimmed as Typst trims it. Today's Typst ends the language at
/// its last letter, so that ```` ```c++ ```` is C with a first line of `++`; it warns that it will end
/// at the first space, which is what was meant.
pub(super) fn raw_parts(raw: &Node) -> (String, String) {
    let of = |kind| raw.children.iter().filter(move |c| c.is(kind));
    let tag = of(SyntaxKind::RawLang).next();
    let mut lang = tag.map_or("", Node::text).to_owned();
    let mut lines: Vec<&str> = of(SyntaxKind::Text).map(Node::text).collect();
    if let Some(first) = of(SyntaxKind::Text).next()
        && tag.is_some_and(|t| t.end == first.start)
    {
        let rest = first.text().find(is_space).unwrap_or(first.text().len());
        lang.push_str(&first.text()[..rest]);
        lines[0] = first.text()[rest..].trim_start_matches(is_space);
        if lines[0].is_empty() {
            lines.remove(0);
        }
    }
    (lang, lines.join("\n"))
}

/// Code as a listing: a raw text, or `#raw("…", lang: "…")` with its text written out.
pub(crate) fn listing(code: &Node, caption: Option<usize>, ctx: &mut Ctx) -> Option<Kind> {
    let (lang, code) = if code.is(SyntaxKind::Raw) {
        raw_parts(code)
    } else {
        let call = call_of(Some(code)).filter(|c| c.name.as_deref() == Some("raw"))?;
        (
            string_of(call.named("lang")).unwrap_or_default(),
            string_of(call.positional(0))?,
        )
    };
    ctx.used.add("code");
    Some(Kind::Listing {
        language: listings_language(&lang.to_lowercase()).to_owned(),
        code,
        caption,
    })
}

/// The notes under a table, in the figure's content after it: each `#text[#super[a] ...]`, as its
/// mark and its text's piece.
fn table_notes(after: &[Node], st: &mut State, ctx: &mut Ctx) -> Vec<(String, usize)> {
    let mut notes = Vec::new();
    for k in 1..after.len() {
        if !after[k - 1].is(SyntaxKind::Hash) {
            continue;
        }
        let Some(text) = call_of(Some(&after[k])).filter(|c| c.name.as_deref() == Some("text"))
        else {
            continue;
        };
        let inside: &[Node] = markup_of(body_of(&text, 0)).map_or(&[], |m| &m.children);
        let first = inside.iter().position(|c| !c.is(SyntaxKind::Space));
        let mark = first
            .filter(|&f| inside[f].is(SyntaxKind::Hash))
            .and_then(|f| call_of(inside.get(f + 1)))
            .filter(|c| c.name.as_deref() == Some("super"));
        let (mark, said) = match (mark, first) {
            (Some(mark), Some(first)) => (
                markup_of(mark.bodies.first().copied()).map_or("", Node::text),
                &inside[first + 2..],
            ),
            _ => ("", inside),
        };
        notes.push((mark.to_owned(), piece(st, ctx, PieceOf::Nodes(said))));
    }
    notes
}

/// A figure: an image, a table, a listing, pseudocode, sub-figures, a composer diagram, or a
/// drawing in Typst.
pub(crate) fn figure_record(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Option<Kind> {
    // code alone in the brackets after the call, as `#figure(caption: […])[ ```…``` ]` has it
    let alone = || {
        let mut inside = significant(markup_of(call.bodies.first().copied())?);
        inside.retain(|n| !n.is(SyntaxKind::Parbreak));
        match inside[..] {
            [only] if only.is(SyntaxKind::Raw) => Some(only),
            _ => None,
        }
    };
    let body = call.positional(0).or_else(alone)?;
    let caption = call
        .named("caption")
        .map(|c| line_piece(st, ctx, PieceOf::Node(c)));
    let placement = match call.named("placement").map(Node::text) {
        Some("auto") => "tbp",
        Some("top") => "t",
        Some("bottom") => "b",
        _ => "ht",
    }
    .to_owned();
    let kind = call.named("kind");
    let algorithm = string_of(kind).as_deref().or(kind.map(Node::text)) == Some("algorithm");
    if algorithm && let Some(kind) = algorithm_record(body, caption, &placement, st, ctx) {
        return Some(kind);
    }
    if !algorithm && let Some(listing) = listing(body, caption, ctx) {
        return Some(listing);
    }
    let figure = |layout| {
        Some(Kind::Figure(Figure {
            layout,
            env: "figure",
            caption,
            placement: placement.clone(),
        }))
    };
    if let Some((path, size)) = image_of(Some(body), &st.file) {
        return figure(Layout::Image { path, size });
    }
    let float = |notes| Float {
        caption,
        placement: placement.clone(),
        notes,
    };
    let inner = call_of(Some(body));
    if let Some(table) = inner
        .as_ref()
        .filter(|c| c.name.as_deref() == Some("table"))
        && let Some(kind) = table_record(table, Some(float(Vec::new())), st, ctx)
    {
        return Some(kind);
    }
    // notes under a table, in the figure's content: [ #table(...) #text(size: 0.9em)[#super[a] ...] ]
    let content: &[Node] = markup_of(Some(body)).map_or(&[], |m| &m.children);
    let table_at = (1..content.len()).find(|&k| {
        content[k - 1].is(SyntaxKind::Hash)
            && call_of(Some(&content[k])).is_some_and(|c| c.name.as_deref() == Some("table"))
    });
    if let Some(at) = table_at
        && let Some(table) = call_of(Some(&content[at]))
    {
        let notes = table_notes(&content[at + 1..], st, ctx);
        if let Some(kind) = table_record(&table, Some(float(notes)), st, ctx) {
            return Some(kind);
        }
    }
    let subfigures =
        |n: &Node, _| call_of(Some(n)).is_some_and(|c| c.name.as_deref() == Some("subfigure"));
    if let Some(grid) = inner.as_ref().filter(|c| c.name.as_deref() == Some("grid"))
        && !find_all(body, &mut { subfigures }).is_empty()
    {
        ctx.used.add("subfigure");
        let mut panels = Vec::new();
        for a in grid.args.iter().filter(|a| a.name.is_none()) {
            panels.extend(panels_of(a.value, "subfigure", st, ctx));
        }
        let align = match grid.named("align").map(Node::text) {
            Some("top") => FigureAlign::Top,
            Some("horizon") => FigureAlign::Centre,
            _ => FigureAlign::Bottom,
        };
        let columns = columns(grid.named("columns"), ctx)
            .filter(|widths| !widths.is_empty())
            .map_or(panels.len(), |widths| widths.len());
        return figure(Layout::Sub {
            panels,
            columns,
            align,
        });
    }
    // anything else is drawn in Typst: a composer diagram, shapes or a table only Typst can work
    // out, compiled to a picture
    let include = body
        .is(SyntaxKind::ModuleInclude)
        .then(|| string_of(body.children.iter().find(|c| c.is(SyntaxKind::Str))))
        .flatten()
        .filter(|i| !i.is_empty());
    ctx.pictures.push(match include {
        Some(include) => Picture {
            include: Some(typst_path(&include, &st.file)),
            file: st.file.clone(),
            ..Picture::default()
        },
        None => Picture {
            body: Some(rooted(body, &st.file)),
            file: st.file.clone(),
            ..Picture::default()
        },
    });
    let env = float_env(kind, body);
    if env != "figure" {
        drawn_note(env, body, st, ctx);
    }
    Some(Kind::Figure(Figure {
        layout: Layout::Picture {
            picture: ctx.pictures.len() - 1,
        },
        env,
        caption,
        placement,
    }))
}

/// The LaTeX float of a figure drawn as a picture, which numbers it as Typst does: by its kind,
/// else by what it holds.
fn float_env(kind: Option<&Node>, body: &Node) -> &'static str {
    let holds_table = || {
        !find_all(body, &mut |n, _| {
            call_of(Some(n)).is_some_and(|c| c.name.as_deref() == Some("table"))
        })
        .is_empty()
    };
    match kind.map(Node::text) {
        Some("table") => "table",
        Some("\"algorithm\"") => "algorithm",
        None | Some("auto") if holds_table() => "table",
        _ => "figure",
    }
}

static SIDES: LazyLock<Regex> = LazyLock::new(|| re(r"^\(\s*1fr\s*,\s*auto\s*\)$"));

/// A cell's markup: a content block's, or that of the `align(...)` around it.
fn cell_markup(cell: &Node) -> Option<&Node> {
    markup_of(Some(cell)).or_else(|| {
        let aligned = call_of(Some(cell)).filter(|c| c.name.as_deref() == Some("align"))?;
        markup_of(body_of(&aligned, 1))
    })
}

/// One side of a CV-style line: each line of a cell's markup (None for an empty one), or the cell
/// itself when it isn't markup.
fn side_lines(cell: &Node) -> Vec<Option<PieceOf<'_>>> {
    match cell_markup(cell) {
        Some(markup) => split_at(&markup.children, |n| n.is(SyntaxKind::Linebreak))
            .into_iter()
            .map(|l| filled(l).then_some(PieceOf::Nodes(l)))
            .collect(),
        None => vec![Some(PieceOf::Node(cell))],
    }
}

/// The panels a grid's cell is when it holds nothing but figures of an image: in brackets,
/// `[#figure(image("a.png")) <a>]`, or the call itself.
fn only_panels(cell: &Node, st: &mut State, ctx: &mut Ctx) -> Option<Vec<Panel>> {
    let is_panel = |node: &Node| {
        call_of(Some(node)).is_some_and(|c| {
            c.name.as_deref() == Some("figure")
                && c.named("kind").is_none()
                && image_of(c.positional(0), "").is_some()
        })
    };
    if is_panel(cell) {
        // read as if in brackets
        let markup = parse_typst(&format!("#{}", cell.text()));
        return Some(panels_of(Some(&markup), "figure", st, ctx));
    }
    let inside = significant(markup_of(Some(cell))?);
    let only = inside.iter().all(|n| {
        is_panel(n)
            || matches!(
                n.kind,
                SyntaxKind::Hash | SyntaxKind::Label | SyntaxKind::Parbreak | SyntaxKind::Semicolon
            )
    });
    (only && inside.iter().any(|n| is_panel(n))).then(|| panels_of(Some(cell), "figure", st, ctx))
}

/// Whether a cell holds what can't go in a cell of a tabular: a float, a list, display maths, a
/// listing or more than one paragraph.
fn holds_blocks(cell: &Node) -> bool {
    !find_all(cell, &mut |n, _| match n.kind {
        SyntaxKind::ListItem
        | SyntaxKind::EnumItem
        | SyntaxKind::TermItem
        | SyntaxKind::Heading => true,
        SyntaxKind::Parbreak => n.start > 0 && !trim(&n.source()[n.end..cell.end - 1]).is_empty(),
        SyntaxKind::Raw => n.text().contains('\n'),
        SyntaxKind::Equation => n.text().starts_with("$ ") || n.text().starts_with("$\n"),
        SyntaxKind::FuncCall => call_of(Some(n)).is_some_and(|c| {
            matches!(
                c.name.as_deref(),
                Some("figure" | "table" | "grid" | "list" | "enum" | "terms")
            )
        }),
        _ => false,
    })
    .is_empty()
}

/// How much text a line of a tabular's cell holds before it should wrap.
const LONG_CELL: usize = 40;

/// Each column's share of the line, from its `1fr`, `40mm`, `30%` or `auto`.
fn shares(widths: &[String]) -> Vec<f64> {
    // ponytail: an A4 page's 160 mm of text, and auto as wide as 1fr; read the page's own size if
    // columns of another paper come out wrong
    let fixed: Vec<Option<f64>> = widths
        .iter()
        .map(|w| {
            w.strip_suffix('%')
                .map(|share| number(share) / 100.0)
                .or_else(|| mm(Some(w)).map(|mm| mm / 160.0))
                .filter(|share| share.is_finite() && *share > 0.0)
        })
        .collect();
    let parts = |w: &String| {
        w.strip_suffix("fr")
            .and_then(|n| n.parse::<f64>().ok())
            .filter(|n| *n > 0.0)
            .unwrap_or(1.0)
    };
    #[allow(clippy::cast_precision_loss, reason = "a handful of columns")]
    let gaps = 0.02 * (widths.len().saturating_sub(1)) as f64;
    let left = (1.0 - gaps - fixed.iter().flatten().sum::<f64>()).max(0.1);
    let all: f64 = widths
        .iter()
        .zip(&fixed)
        .filter(|(_, f)| f.is_none())
        .map(|(w, _)| parts(w))
        .sum();
    widths
        .iter()
        .zip(&fixed)
        .map(|(w, f)| f.unwrap_or_else(|| left * parts(w) / all))
        .collect()
}

/// A grid of separate figures, a CV-style line of text with something on the right, columns side
/// by side, or a plain grid as a tabular; a picture when only Typst can tell its cells.
pub(crate) fn grid_record(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Kind {
    let written = written_out(call, &ctx.facts);
    let widths = columns(call.named("columns"), ctx);
    // a cell over several columns or rows, or at a place of its own, needs Typst's own layout
    let merged = find_all(call.node, &mut |n, _| {
        call_of(Some(n)).is_some_and(|c| {
            c.name.as_deref() == Some("grid.cell")
                && ["colspan", "rowspan", "x", "y"]
                    .iter()
                    .any(|name| c.named(name).is_some())
        })
    });
    let (Some(written), Some(mut widths), true) = (written, widths, merged.is_empty()) else {
        return drawn("grid", call.node, st, ctx);
    };
    let Some(call) = call_of(Some(&written)) else {
        return Kind::Raw {
            latex: String::new(),
        };
    };
    if widths.is_empty() {
        widths.push("auto".to_owned());
    }
    let given = call.named("columns");
    let cells: Vec<&Node> = call
        .args
        .iter()
        .filter(|a| a.name.is_none())
        .filter_map(|a| a.value)
        .collect();
    let panels: Option<Vec<Vec<Panel>>> = cells
        .iter()
        .map(|cell| only_panels(cell, st, ctx))
        .collect();
    if let Some(panels) = panels.filter(|p| !p.is_empty()) {
        let panels = panels.concat();
        let columns = panels.len().min(widths.len());
        return Kind::Figure(Figure {
            layout: Layout::Separate { panels, columns },
            env: "figure",
            caption: None,
            placement: "ht".to_owned(),
        });
    }
    let long = |cell: &Node| {
        cell_markup(cell).is_some_and(|m| {
            split_at(&m.children, |n| n.is(SyntaxKind::Linebreak))
                .into_iter()
                .any(|line| {
                    let text: usize = line.iter().map(|n| n.text().chars().count()).sum();
                    text > LONG_CELL
                })
        })
    };
    let shared = widths.iter().any(|w| w.ends_with("fr"));
    let blocks = cells.iter().any(|c| holds_blocks(c));
    if let ([left, right], Some(columns), false) = (cells.as_slice(), given, blocks)
        && columns.is(SyntaxKind::Array)
        && SIDES.is_match(columns.text())
    {
        // what on the left and what on the right, each line of the two side by side
        let (left, right) = (side_lines(left), side_lines(right));
        let mut lines = Vec::new();
        for i in 0..left.len().max(right.len()) {
            let mut side = |lines: &[Option<PieceOf<'_>>]| {
                lines
                    .get(i)
                    .copied()
                    .flatten()
                    .map(|of| line_piece(st, ctx, of))
            };
            let l = side(&left);
            lines.push((l, side(&right)));
        }
        return Kind::Sides { lines };
    }
    // each column aligned as its first cell's align(...) has it
    let align = |cell: &&Node| {
        let call = call_of(Some(cell)).filter(|c| c.name.as_deref() == Some("align"));
        match call.and_then(|c| align_of(c.positional(0)).h).as_deref() {
            Some("center") => 'c',
            Some("right") => 'r',
            _ => 'l',
        }
    };
    let count = widths.len();
    let mut aligns: String = cells.iter().take(count).map(align).collect();
    while aligns.len() < count {
        aligns.push('l');
    }
    let wraps = cells.iter().any(|c| long(c));
    // a minipage each, or the cells of a tabular
    let minipages = blocks || (shared && wraps);
    let write = if minipages { piece } else { line_piece };
    let cells = cells
        .iter()
        .map(|c| write(st, ctx, PieceOf::Node(cell_markup(c).unwrap_or(c))))
        .collect();
    if minipages {
        return Kind::Columns {
            widths: shares(&widths),
            align: aligns,
            cells,
        };
    }
    Kind::Grid {
        columns: count,
        align: aligns,
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // convert-b-10
    #[test]
    fn columns_share_the_line() {
        let read = |widths: &[&str]| {
            let widths: Vec<String> = widths.iter().map(|w| (*w).to_owned()).collect();
            shares(&widths)
                .iter()
                .map(|s| format!("{s:.2}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(read(&["1fr", "1fr"]), ["0.49", "0.49"]);
        assert_eq!(read(&["2fr", "auto"]), ["0.65", "0.33"]);
        assert_eq!(read(&["40mm", "1fr"]), ["0.25", "0.73"]);
        assert_eq!(read(&["30%", "1fr"]), ["0.30", "0.68"]);
        assert_eq!(read(&["auto"]), ["1.00"]);
    }
}
