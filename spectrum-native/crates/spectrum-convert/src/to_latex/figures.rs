//! Figures and grids: an image, a table, a listing, pseudocode, sub-figures, a composer diagram or
//! a drawing in Typst; a grid of separate figures, a CV-style line, or a plain grid as a tabular.

use std::sync::LazyLock;

use regex::Regex;

use super::algorithm::algorithm_record;
use super::constructs::{align_of, body_of, column_count, filled, split_at};
use super::emit::{PieceOf, label_after, piece};
use super::jsre::re;
use super::state::{Ctx, Figure, Kind, Layout, Panel, Picture, State};
use super::tables::{Float, table_record};
use crate::floats::{FigureAlign, FigureSize, SizeMode};
use crate::js::{is_space, trim};
use crate::typst_read::{
    Call, Node, SyntaxKind, call_of, find_all, markup_of, significant, string_of,
};

/// The listings language of a Typst raw block's.
fn listings_language(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "python" | "py" => "Python",
        "c" => "C",
        "cpp" | "c++" => "C++",
        "java" => "Java",
        "matlab" => "Matlab",
        "bash" | "sh" => "bash",
        "sql" => "SQL",
        "javascript" | "js" => "JavaScript",
        "html" => "HTML",
        "latex" | "tex" => "TeX",
        "r" => "R",
        "rust" => "Rust",
        "go" => "Go",
        "ruby" => "Ruby",
        "haskell" => "Haskell",
        "fortran" => "Fortran",
        "csharp" => "[Sharp]C",
        "xml" => "XML",
        "typst" => "",
        _ => return None,
    })
}

static SCALE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d+(?:\.\d+)?)%$"));
static LENGTH_MM: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d*\.?\d+)(mm|cm|in|pt)$"));
static LEADING_SLASHES: LazyLock<Regex> = LazyLock::new(|| re(r"^/+"));

/// A path as the project has it, without the `/` Typst starts it with.
pub(crate) fn from_root(path: &str) -> String {
    LEADING_SLASHES.replace(path, "").into_owned()
}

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

/// A Typst image call's path and its size as the table tool's `FigureSize`, or None.
fn image_of(node: Option<&Node>) -> Option<(String, Option<FigureSize>)> {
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
    Some((from_root(&path), size))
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
        let path = image_of(call.positional(0)).map(|(path, _)| path);
        let caption = call
            .named("caption")
            .map(|c| piece(st, ctx, PieceOf::Node(c)));
        out.push(Panel {
            path: path.unwrap_or_default(),
            caption,
            label: label_after(nodes, k + 2).0.unwrap_or_default(),
        });
    }
    out
}

static RAW_BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r"^```(\w*)\n?([\s\S]*?)\n?\s*```$"));

/// Code without the indent all its lines share.
fn dedent(code: &str) -> String {
    let lines: Vec<&str> = code
        .strip_prefix('\n')
        .unwrap_or(code)
        .split('\n')
        .collect();
    let indent = lines
        .iter()
        .filter(|l| !trim(l).is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let cut: Vec<String> = lines
        .iter()
        .map(|l| l.chars().skip(indent).collect())
        .collect();
    cut.join("\n").trim_end_matches(is_space).to_owned()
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
    let body = call.positional(0)?;
    let caption = call
        .named("caption")
        .map(|c| piece(st, ctx, PieceOf::Node(c)));
    let placement = match call.named("placement").map(Node::text) {
        Some("auto") => "tbp",
        Some("top") => "t",
        Some("bottom") => "b",
        _ => "ht",
    }
    .to_owned();
    let kind = call.named("kind");
    if string_of(kind).as_deref().or(kind.map(Node::text)) == Some("algorithm") {
        return Some(algorithm_record(body, caption, placement, st, ctx));
    }
    if body.is(SyntaxKind::Raw) {
        let m = RAW_BLOCK.captures(trim(body.text()));
        ctx.used.add("code");
        let lang = m
            .as_ref()
            .map_or("", |m| m.get(1).map_or("", |g| g.as_str()));
        return Some(Kind::Listing {
            language: listings_language(&lang.to_lowercase())
                .unwrap_or(lang)
                .to_owned(),
            code: m.as_ref().map(|m| dedent(&m[2])).unwrap_or_default(),
            caption,
        });
    }
    let figure = |layout| {
        Some(Kind::Figure(Figure {
            layout,
            caption,
            placement: placement.clone(),
        }))
    };
    if let Some((path, size)) = image_of(Some(body)) {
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
    {
        return Some(table_record(table, Some(float(Vec::new())), st, ctx));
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
        return Some(table_record(&table, Some(float(notes)), st, ctx));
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
        let columns = column_count(grid.named("columns"), panels.len());
        return figure(Layout::Sub {
            panels,
            columns,
            align,
        });
    }
    // anything else is drawn in Typst: a composer diagram or shapes, compiled to a picture
    let include = body
        .is(SyntaxKind::ModuleInclude)
        .then(|| string_of(body.children.iter().find(|c| c.is(SyntaxKind::Str))))
        .flatten()
        .filter(|i| !i.is_empty());
    ctx.pictures.push(match include {
        Some(include) => Picture {
            include: Some(from_root(&include)),
            file: st.file.clone(),
            ..Picture::default()
        },
        None => Picture {
            body: Some(body.text().to_owned()),
            file: st.file.clone(),
            ..Picture::default()
        },
    });
    figure(Layout::Picture {
        picture: ctx.pictures.len() - 1,
    })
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

/// A grid of separate figures, a CV-style line of text with something on the right, or a plain
/// grid as a tabular.
pub(crate) fn grid_record(call: &Call<'_>, st: &mut State, ctx: &mut Ctx) -> Kind {
    let cells: Vec<&Node> = call
        .args
        .iter()
        .filter(|a| a.name.is_none())
        .filter_map(|a| a.value)
        .collect();
    let figure_in = |cell: &&Node| {
        let nodes = markup_of(Some(cell)).map(significant).unwrap_or_default();
        nodes.first().is_some_and(|n| n.is(SyntaxKind::Hash))
            && call_of(nodes.get(1).copied()).is_some_and(|c| c.name.as_deref() == Some("figure"))
    };
    if !cells.is_empty() && cells.iter().all(figure_in) {
        let mut panels = Vec::new();
        for cell in &cells {
            panels.extend(panels_of(Some(cell), "figure", st, ctx));
        }
        let columns = panels.len();
        return Kind::Figure(Figure {
            layout: Layout::Separate { panels, columns },
            caption: None,
            placement: "ht".to_owned(),
        });
    }
    let columns = call.named("columns");
    if let ([left, right], Some(columns)) = (cells.as_slice(), columns)
        && columns.is(SyntaxKind::Array)
        && SIDES.is_match(columns.text())
    {
        // what on the left and what on the right, each line of the two side by side
        let (left, right) = (side_lines(left), side_lines(right));
        let mut lines = Vec::new();
        for i in 0..left.len().max(right.len()) {
            let mut side = |lines: &[Option<PieceOf<'_>>]| {
                lines.get(i).copied().flatten().map(|of| piece(st, ctx, of))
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
    let count = column_count(columns, 1);
    let mut aligns: String = cells.iter().take(count).map(align).collect();
    while aligns.len() < count {
        aligns.push('l');
    }
    let cells = cells
        .iter()
        .map(|c| piece(st, ctx, PieceOf::Node(cell_markup(c).unwrap_or(c))))
        .collect();
    Kind::Grid {
        columns: count,
        align: aligns,
        cells,
    }
}
