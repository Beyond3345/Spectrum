//! The block constructs (2.8's `blockPass`): the figures, tables, pseudocode, theorems, title
//! page and abstract in text, each held as a block with its pieces.

use super::context::{Ctx, Standalone};
use super::inline::styled_groups;
use super::re::{self, all, exec, g, re, replace, rewrite, span, test};
use super::state::{
    Algorithm, BlockKind, Figure, Graphic, ImageSize, Layout, Panel, PanelLabels, State, Theorem,
};
use super::tables::table_record;
use super::{command_uses, some_label};
use crate::floats::{FigureSize, SizeMode, typst_markup};
use crate::js::trim;
use crate::latex_read::{
    Env, brace_arg, command_args, environments, inside, key_values, length_mm, mask_comments,
    math_spans, optional_arg, splice,
};

const TABLES: [&str; 6] = [
    "table",
    "table*",
    "tabular",
    "tabularx",
    "xltabular",
    "threeparttable",
];

/// The figures, tables, pseudocode, theorems, title page and abstract in text, each held as a
/// block with its pieces.
pub(crate) fn block_pass(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let theorems = ctx.facts.theorem_names();
    let mut names = vec![
        "figure",
        "figure*",
        "table",
        "table*",
        "algorithm",
        "algorithmic",
        "titlepage",
        "abstract",
        "tabular",
        "tabularx",
        "xltabular",
        "threeparttable",
        "multicols",
        "multicols*",
    ];
    names.extend(theorems.iter().map(String::as_str));
    names.push("proof");
    if ctx.facts.solution {
        names.push("solution");
    }
    splice(text, &environments(text, &names), |env| {
        let name = env.name.as_str();
        let kind = if name.starts_with("figure") {
            BlockKind::Figure(Box::new(figure_record(&env.body, st, ctx)))
        } else if TABLES.contains(&name) {
            table_record(env, st, ctx)
        } else if name == "algorithm" {
            BlockKind::Algorithm(algorithm_record(&env.body, true, st, ctx))
        } else if name == "algorithmic" {
            // pseudocode in the text, without a float
            let own = format!("\\begin{{algorithmic}}{}\\end{{algorithmic}}", env.body);
            BlockKind::Algorithm(algorithm_record(&own, false, st, ctx))
        } else if name == "titlepage" {
            // a title page, after the rule card: centred, each \par a line of its own
            let groups = styled_groups(&env.body, st, true);
            let lines = replace(re!(r"\\par(?![A-Za-z])"), &groups, |_| "\n\n".to_owned());
            BlockKind::Titlepage {
                body: piece(st, ctx, &lines, true),
            }
        } else if name == "abstract" {
            BlockKind::Abstract {
                body: piece(st, ctx, &env.body, true),
            }
        } else if name.starts_with("multicols") {
            let count = brace_arg(&env.body, 0);
            let columns = count.as_ref().map_or(f64::NAN, |c| re::number(&c.arg));
            let body = count
                .as_ref()
                .map_or(env.body.as_str(), |c| &env.body[c.end..]);
            BlockKind::Columns {
                count: if columns.is_nan() || columns == 0.0 {
                    2.0
                } else {
                    // multicol's own limit
                    columns.min(20.0)
                },
                body: piece(st, ctx, body, true),
            }
        } else {
            BlockKind::Theorem(theorem_record(name, &env.body, st, ctx))
        };
        st.block(kind)
    })
}

/// A piece of LaTeX for pandoc to write as Typst: its number. block: it may hold paragraphs and
/// constructs of its own.
pub(crate) fn piece(st: &mut State, ctx: &mut Ctx, latex: &str, block: bool) -> usize {
    let text = if block {
        block_pass(latex, st, ctx)
    } else {
        trim(latex).to_owned()
    };
    st.pieces.push(text);
    st.pieces.len() - 1
}

/// A command's use in text: its arguments and where it is.
pub(crate) struct Use {
    pub args: Vec<Option<String>>,
    pub start: usize,
    pub end: usize,
}

impl Use {
    pub(crate) fn arg(&self, n: usize) -> &str {
        self.args.get(n).and_then(Option::as_deref).unwrap_or("")
    }
}

/// A command's first (or last) use in text that has its arguments, or None.
pub(crate) fn command_in(text: &str, name: &str, spec: &str, last: bool) -> Option<Use> {
    let mut uses = command_uses(text, name, false)
        .into_iter()
        .filter_map(|(start, after)| {
            let parsed = command_args(text, after, spec)?;
            Some(Use {
                args: parsed.args,
                start,
                end: parsed.end,
            })
        });
    if last { uses.next_back() } else { uses.next() }
}

/// A command's label argument, trimmed.
pub(crate) fn label_in(text: &str) -> Option<String> {
    command_in(text, "label", "m", false).map(|l| trim(l.arg(0)).to_owned())
}

/// text without the spans of the given environments, which may reach past its end.
pub(crate) fn without(text: &str, envs: &[Env]) -> String {
    let mut out = String::new();
    let mut last = 0;
    for env in envs {
        out.push_str(re::slice(text, last, env.start));
        out.push(' ');
        last = env.end;
    }
    out.push_str(re::slice(text, last, text.len()));
    out
}

/// `\includegraphics` options as a size, or None for the image's own size. trim is kept, for the
/// notes.
fn image_size(options: &str) -> Option<ImageSize> {
    let kv = key_values(options);
    let filled = |key: &str| kv.get(key).filter(|v| !v.is_empty());
    let (width, height) = (filled("width"), filled("height"));
    let trim = if kv.has("trim") || kv.has("viewport") {
        kv.get("trim")
            .or_else(|| kv.get("viewport"))
            .filter(|t| !t.is_empty())
    } else {
        None
    };
    let size = |mode: Option<SizeMode>, fraction: f64, width: f64, height: f64, scale: f64| {
        Some(ImageSize {
            size: FigureSize {
                mode: mode.unwrap_or_default(),
                fraction,
                width,
                height,
                scale,
                trim: trim.map(|_| [1.0; 4]),
            },
            natural: mode.is_none(),
        })
    };
    if let Some(fraction) = width.and_then(share_of) {
        return size(Some(SizeMode::Line), fraction, 0.0, 0.0, 1.0);
    }
    match (width.and_then(length_mm), height.and_then(length_mm)) {
        (Some(w), Some(h)) => return size(Some(SizeMode::Box), 1.0, w, h, 1.0),
        (Some(w), _) => return size(Some(SizeMode::Width), 1.0, w, 0.0, 1.0),
        (None, Some(h)) if width.is_none() => {
            return size(Some(SizeMode::Height), 1.0, 0.0, h, 1.0);
        }
        _ => {}
    }
    if let Some(scale) = kv.get("scale") {
        let scale = re::number(scale);
        let scale = if scale.is_nan() || scale == 0.0 {
            1.0
        } else {
            scale
        };
        return size(Some(SizeMode::Scale), 1.0, 0.0, 0.0, scale);
    }
    trim.and_then(|_| size(None, 1.0, 0.0, 0.0, 1.0))
}

/// The pictures in a figure's or panel's LaTeX, in order, each with where it is: an image, a
/// picture token or a standalone drawing.
fn graphics_in(text: &str, st: &State, ctx: &mut Ctx) -> Vec<((usize, usize), Graphic)> {
    let found = all(
        re!(r"SPXR(\d+)X|\\(includestandalone|includegraphics)\*?(?![A-Za-z])"),
        text,
    );
    found
        .iter()
        .filter_map(|m| {
            let (start, after) = span(m);
            if let Some(n) = re::opt(m, 1) {
                let n = n.parse().unwrap_or(usize::MAX);
                return Some(((start, after), Graphic::Picture { n, size: None }));
            }
            let args = command_args(text, after, "om")?;
            let size = image_size(args.get(0));
            let name = trim(args.get(1));
            let graphic = if g(m, 2) == "includestandalone" {
                // the drawing's PDF beside it, or the drawing compiled now
                match ctx.standalone(st, name) {
                    Standalone::Picture(n) => Graphic::Picture { n, size },
                    Standalone::Pdf(path) => Graphic::Standalone {
                        path: Some(path),
                        size,
                    },
                    Standalone::Missing => Graphic::Standalone { path: None, size },
                }
            } else {
                if size.as_ref().is_some_and(|s| s.size.trim.is_some()) {
                    ctx.note(
                        st,
                        "\\includegraphics",
                        format!("Typst cannot crop an image, so {name} is shown whole. Crop the file itself."),
                    );
                }
                Graphic::Image {
                    path: ctx.image(st, name),
                    size,
                }
            };
            Some(((start, args.end), graphic))
        })
        .collect()
}

/// A caption's words as a piece. A label LaTeX has in it is its float's, which gets it.
pub(crate) fn caption_piece(st: &mut State, ctx: &mut Ctx, latex: &str) -> usize {
    piece(st, ctx, &without_labels(latex), false)
}

fn without_labels(latex: &str) -> String {
    replace(re!(r"\\label\s*\{[^}]*\}"), latex, |_| String::new())
}

/// The commands that only lay a float out, and their arguments; what `\resizebox` holds stays.
const LAYOUT: [(&str, &str); 23] = [
    ("centering", ""),
    ("raggedright", ""),
    ("raggedleft", ""),
    ("hfil", ""),
    ("hfill", ""),
    ("vfill", ""),
    ("quad", ""),
    ("qquad", ""),
    ("noindent", ""),
    ("leavevmode", ""),
    ("phantomcaption", ""),
    ("phantomsubcaption", ""),
    ("ContinuedFloat", ""),
    ("captionsetup", "om"),
    ("hspace", "m"),
    ("vspace", "m"),
    ("setlength", "mm"),
    ("addtolength", "mm"),
    ("renewcommand", "mom"),
    ("rowcolors", "ommm"),
    ("resizebox", "mm"),
    ("scalebox", "mo"),
    ("setcounter", "mm"),
];

/// What a float's LaTeX has beside its pictures or tables (cut), its caption, its label and its
/// layout: a source line, a note, another caption. None when there is nothing to read.
pub(crate) fn rest_of(text: &str, cut: &[(usize, usize)], st: &State) -> Option<String> {
    let caption = command_in(text, "caption", "om", true).map(|c| (c.start, c.end));
    let mut cut: Vec<(usize, usize)> = cut
        .iter()
        .filter(|(start, _)| !caption.is_some_and(|c| inside(&[c], *start)))
        .copied()
        .chain(caption)
        .collect();
    cut.sort_unstable();
    let text = without_labels(&splice(text, &cut, |_| " ".to_owned()));
    // another caption, and the caption package's \caption*, print as text
    let text = rewrite(&text, re!(r"\\caption(of)?\*?(?![A-Za-z])"), |m, t| {
        let spec = if g(m, 1).is_empty() { "om" } else { "mom" };
        let args = command_args(t, span(m).1, spec)?;
        Some((format!("{} ", args.args.last()?.as_deref()?), args.end))
    });
    let text = rewrite(&text, re!(r"\\([A-Za-z]+)\*?"), |m, t| {
        let (_, spec) = LAYOUT.iter().find(|(name, _)| *name == g(m, 1))?;
        Some((" ".to_owned(), command_args(t, span(m).1, spec)?.end))
    });
    let text = rewrite(
        &text,
        re!(
            r"\\(begin|end)\s*\{(center|flushleft|flushright|threeparttable|adjustbox|subtable|subfigure|minipage)\}"
        ),
        |m, t| {
            let takes = match g(m, 2) {
                "adjustbox" => "m",
                "subtable" | "subfigure" | "minipage" => "ooom",
                _ => "",
            };
            let end = span(m).1;
            let args = command_args(t, end, takes).filter(|_| g(m, 1) == "begin");
            Some((" ".to_owned(), args.map_or(end, |a| a.end)))
        },
    );
    let typst = |m: &re::Caps<'_>| {
        let n = g(m, 1).parse().ok().and_then(|n: usize| st.inlines.get(n));
        n.map_or("", |i| i.text.as_str())
    };
    let text = replace(re!(r"SPXI(\d+)X"), &text, |m| {
        let space = test(re!(r"^#[hv]\("), typst(m));
        if space { " " } else { g(m, 0) }.to_owned()
    });
    let text = replace(re!(r"\{[\s%]*\}"), &text, |_| " ".to_owned());
    let edge = re!(
        r"^(?:\s|~|\\\\(?:\s*\[[^\]]*\])?|\\par(?![A-Za-z]))+|(?:\s|~|\\\\(?:\s*\[[^\]]*\])?|\\par(?![A-Za-z]))+$"
    );
    let text = replace(edge, &text, |_| String::new());
    // what a reader would see: not a space or a size, which the inline pass made tokens
    let seen = replace(re!(r"SPXI(\d+)X"), &text, |m| {
        let layout = test(re!(r"^(?:$|#(?:text|set text|line)\(|\])"), typst(m));
        if layout { " " } else { "x" }.to_owned()
    });
    let seen = replace(
        re!(r"SPXC\d+X|\\(?!include(?:graphics|standalone))[A-Za-z]+\*?"),
        &seen,
        |_| " ".to_owned(),
    );
    test(re!(r"[\p{L}\p{N}]"), &seen).then_some(text)
}

/// The panels of a figure: each sub-figure's or minipage's pictures, caption, label and text.
fn panels_of(envs: &[Env], st: &mut State, ctx: &mut Ctx) -> Vec<Panel> {
    envs.iter()
        .map(|env| {
            let args = command_args(&env.body, 0, "ooom");
            let body = &env.body[args.as_ref().map_or(0, |a| a.end)..];
            let caption = command_in(body, "caption", "om", true);
            let (cut, graphics): (Vec<_>, Vec<_>) = graphics_in(body, st, ctx).into_iter().unzip();
            let text = rest_of(body, &cut, st);
            Panel {
                graphics,
                text: text.map(|t| piece(st, ctx, &t, true)),
                top: body.contains("\\vtop"),
                centre: args.as_ref().is_some_and(|a| trim(a.get(0)) == "c"),
                caption: caption.map(|c| caption_piece(st, ctx, c.arg(1))),
                label: some_label(label_in(body)),
            }
        })
        .collect()
}

/// A share of the line, `0.4\textwidth`; None for any other length.
fn share_of(length: &str) -> Option<f64> {
    let m = exec(
        re!(r"^\s*(\d*\.?\d*)\s*\\(?:linewidth|textwidth|columnwidth|hsize)\s*$"),
        length,
    )?;
    Some(if g(&m, 1).is_empty() {
        1.0
    } else {
        re::number(g(&m, 1))
    })
}

/// How many panels the first row has: a new row starts after `\par`, a blank line or `\\`, or
/// where the line is full. Each panel: where it is and its share of the line, 0 for unknown.
fn first_row(inner: &str, panels: &[((usize, usize), f64)]) -> usize {
    let mut count = 1;
    let mut full = panels.first().map_or(0.0, |p| p.1);
    for pair in panels.windows(2) {
        full += pair[1].1;
        if full > 1.01
            || test(
                re!(r"\\par\b|\n[ \t]*\n|\\\\"),
                re::slice(inner, pair[0].0.1, pair[1].0.0),
            )
        {
            break;
        }
        count += 1;
    }
    count
}

/// A figure: one picture, sub-figures (a), (b), side-by-side figures or pictures under one
/// caption, or any content; and what else it has to read, as notes under it.
pub(crate) fn figure_record(body: &str, st: &mut State, ctx: &mut Ctx) -> Figure {
    let placement = optional_arg(body, 0);
    let from = placement.as_ref().map_or(0, |p| p.end);
    let inner = &body[from..];
    let mut panels = environments(inner, &["subfigure"]);
    let subs = !panels.is_empty();
    if !subs {
        panels = environments(inner, &["minipage"]);
        // a minipage alone is only a box around the figure
        if let [only] = panels.as_slice() {
            let args = command_args(&only.body, 0, "ooom").map_or(0, |a| a.end);
            let open = format!(
                "{}{}{}{}",
                &body[..from],
                &inner[..only.start],
                &only.body[args..],
                &inner[only.end..]
            );
            return figure_record(&open, st, ctx);
        }
    }
    let own = without(inner, &panels);
    let caption = command_in(&own, "caption", "om", true);
    let mut figure = Figure {
        placement: placement.map_or(String::new(), |p| p.arg),
        caption: caption.map(|c| caption_piece(st, ctx, c.arg(1))),
        label: some_label(label_in(&own)),
        notes: Vec::new(),
        table: false,
        layout: Layout::Content(0),
    };
    let mut cut = Vec::new();
    if panels.is_empty() {
        let mut graphics = graphics_in(&own, st, ctx);
        if graphics.is_empty() {
            // anything else (text, a box) goes in the figure as it is
            let caption = command_in(&own, "caption", "om", true).map(|c| (c.start, c.end));
            let caption: Vec<_> = caption.into_iter().collect();
            let content = without_labels(&splice(&own, &caption, |_| String::new()));
            figure.layout = Layout::Content(piece(st, ctx, &content, true));
            return figure;
        }
        cut = graphics.iter().map(|(at, _)| *at).collect();
        figure.layout = if graphics.len() == 1 {
            Layout::Single(graphics.remove(0).1)
        } else {
            let widths: Vec<_> = graphics
                .iter()
                .map(|(at, graphic)| {
                    let size = graphic.size().map(|s| &s.size);
                    let share = size.filter(|s| s.mode == SizeMode::Line);
                    (*at, share.map_or(0.0, |s| s.fraction))
                })
                .collect();
            Layout::Panels {
                labels: PanelLabels::None,
                columns: first_row(&own, &widths),
                panels: graphics
                    .into_iter()
                    .map(|(_, graphic)| Panel {
                        graphics: vec![graphic],
                        ..Panel::default()
                    })
                    .collect(),
            }
        };
    } else {
        let widths: Vec<_> = panels
            .iter()
            .map(|env| {
                let width = command_args(&env.body, 0, "ooom").and_then(|a| share_of(a.get(3)));
                ((env.start, env.end), width.unwrap_or(0.0))
            })
            .collect();
        let columns = first_row(inner, &widths);
        let panels = panels_of(&panels, st, ctx);
        let labels = if subs {
            PanelLabels::Sub
        } else if panels.iter().any(|p| p.caption.is_some()) {
            // the caption of them all has no number of its own
            figure.notes.extend(figure.caption.take());
            PanelLabels::Separate
        } else {
            PanelLabels::None
        };
        figure.layout = Layout::Panels {
            labels,
            panels,
            columns,
        };
    }
    let rest = rest_of(&own, &cut, st).map(|rest| piece(st, ctx, &rest, true));
    figure.notes.extend(rest);
    figure
}

/// One pseudocode statement's line: its words and what follows them, as LaTeX for a piece.
fn joined(head: &[&str]) -> String {
    let parts: Vec<&str> = head.iter().copied().filter(|p| !p.is_empty()).collect();
    parts.join(" ")
}

fn keyword(name: &str) -> &'static str {
    match name {
        "if" => "if",
        "then" => "then",
        "else" => "else",
        "for" => "for",
        "forall" => "for all",
        "do" => "do",
        "while" => "while",
        "repeat" => "repeat",
        "until" => "until",
        "loop" => "loop",
        "return" => "return",
        "function" => "function",
        "procedure" => "procedure",
        _ => "else if",
    }
}

/// Pseudocode: the caption, the label and each statement of the algorithmic as a line of the
/// house list.
#[allow(
    clippy::too_many_lines,
    reason = "algpseudocode's statements, one arm each, in 2.8's order"
)]
fn algorithm_record(body: &str, float: bool, st: &mut State, ctx: &mut Ctx) -> Algorithm {
    let placement = optional_arg(body, 0);
    let inner = placement.as_ref().map_or(body, |p| &body[p.end..]);
    let algorithmic = environments(inner, &["algorithmic"]).into_iter().next();
    let own = match &algorithmic {
        Some(env) => without(inner, std::slice::from_ref(env)),
        None => inner.to_owned(),
    };
    let caption = command_in(&own, "caption", "om", true);
    let label = some_label(label_in(&own));
    let code = algorithmic.as_ref().map_or(String::new(), |a| {
        re::replace_first(re!(r"^\s*\[[^\]]*\]"), &a.body, |_| String::new())
    });
    // algpseudocode's statements, each starting a line of the house list
    let marks: Vec<(String, usize, usize)> = all(
        re!(
            r"\\(Require|Ensure|State|Statex|If|ElsIf|Else|EndIf|For|ForAll|EndFor|While|EndWhile|Repeat|Until|Loop|EndLoop|Function|EndFunction|Procedure|EndProcedure)(?![A-Za-z])"
        ),
        &code,
    )
    .iter()
    .map(|m| (g(m, 1).to_owned(), span(m).0, span(m).1))
    .collect();
    let mut inputs = Vec::new();
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut level = 0usize;
    // what is before the first statement
    let first = marks.first().map_or(code.len(), |m| m.1);
    let known = !marks.is_empty();
    if known && let Some(before) = rest_of(&code[..first], &[], st) {
        lines.push((0, piece(st, ctx, &before, false)));
    }
    for (i, (name, _, after)) in marks.iter().enumerate() {
        let name = name.as_str();
        let until = marks.get(i + 1).map_or(code.len(), |next| next.1);
        let takes = match name {
            "If" | "ElsIf" | "For" | "ForAll" | "While" | "Until" => "m",
            "Function" | "Procedure" => "mm",
            _ => "",
        };
        let parsed = if takes.is_empty() {
            None
        } else {
            command_args(&code, *after, takes)
        };
        let at = parsed.as_ref().map_or(*after, |p| p.end);
        let rest = replace(
            re!(r"\\Comment\s*\{((?:[^{}]|\{[^{}]*\})*)\}"),
            re::slice(&code, at, until),
            |m| format!(" {} {}", st.inline("#h(1fr) $triangle.r$"), g(m, 1)),
        );
        let returns = st.inline("*return*");
        let rest = replace(re!(r"\\Return(?![A-Za-z])"), &rest, |_| returns.clone());
        let rest = trim(&rest);
        let call = match &parsed {
            Some(p) if takes == "mm" => {
                let name = st.inline(&format!("#smallcaps[{}];", typst_markup(p.get(0))));
                format!("{name}({})", p.get(1))
            }
            _ => String::new(),
        };
        let condition = parsed.as_ref().map_or("", |p| p.get(0));
        let mut word = |name: &str| st.inline(&format!("*{}*", keyword(name)));
        let (text, at_level) = match name {
            "Require" | "Ensure" => {
                let text = piece(st, ctx, rest, false);
                inputs.push((
                    if name == "Require" {
                        "Input:"
                    } else {
                        "Output:"
                    },
                    text,
                ));
                continue;
            }
            "State" | "Statex" => (rest.to_owned(), level),
            "If" => {
                level += 1;
                (
                    joined(&[&word("if"), condition, &word("then"), rest]),
                    level - 1,
                )
            }
            "ElsIf" => (
                joined(&[&word("elseif"), condition, &word("then"), rest]),
                level.saturating_sub(1),
            ),
            "Else" => (joined(&[&word("else"), rest]), level.saturating_sub(1)),
            "For" | "ForAll" | "While" => {
                let first = match name {
                    "For" => "for",
                    "ForAll" => "forall",
                    _ => "while",
                };
                level += 1;
                (
                    joined(&[&word(first), condition, &word("do"), rest]),
                    level - 1,
                )
            }
            "Repeat" | "Loop" => {
                level += 1;
                (joined(&[&word(&name.to_lowercase()), rest]), level - 1)
            }
            "Until" => {
                level = level.saturating_sub(1);
                (joined(&[&word("until"), condition, rest]), level)
            }
            "Function" | "Procedure" => {
                level += 1;
                (
                    joined(&[&word(&name.to_lowercase()), &call, rest]),
                    level - 1,
                )
            }
            _ => {
                // the block ends: algpseudocode's noend layout, where indentation shows the blocks
                level = level.saturating_sub(1);
                continue;
            }
        };
        lines.push((at_level, piece(st, ctx, &text, false)));
    }
    // pseudocode in other commands (algorithm2e's) stays as its LaTeX, for a person to write again
    let source = (!known && rest_of(inner, &[], st).is_some())
        .then(|| pseudocode_source(st).unwrap_or_else(|| st.restore(inner)));
    if source.is_some() {
        ctx.note(
            st,
            "\\begin{algorithm",
            "This pseudocode is in commands Spectrum doesn’t know, so its LaTeX was kept as code. Write it again in Typst, or in algpseudocode’s commands before converting.",
        );
    }
    if float && !known {
        ctx.used.insert("code".to_owned());
    }
    ctx.used.insert("algorithm".to_owned());
    Algorithm {
        float,
        source,
        placement: placement.map_or(String::new(), |p| p.arg),
        caption: caption.map(|c| caption_piece(st, ctx, c.arg(1))),
        label,
        inputs,
        lines,
        numbered: test(
            re!(r"^\s*\[\s*1\s*\]"),
            algorithmic.as_ref().map_or("", |a| a.body.as_str()),
        ),
    }
}

/// The LaTeX of the pseudocode being read, as the file has it, without its caption and label.
fn pseudocode_source(st: &State) -> Option<String> {
    let before = st.blocks.iter().filter(|b| b.name() == "algorithm").count();
    let masked = mask_comments(&st.source);
    let envs = environments(&masked, &["algorithm", "algorithm*", "algorithmic"]);
    let env = envs.get(before)?;
    let body = &st.source[env.body_start..env.body_start + env.body.len()];
    let body = &body[optional_arg(body, 0).map_or(0, |p| p.end)..];
    let caption = command_in(body, "caption", "om", true).map(|c| (c.start, c.end));
    let caption: Vec<_> = caption.into_iter().collect();
    let kept = without_labels(&splice(body, &caption, |_| String::new()));
    let lines: Vec<&str> = kept.lines().filter(|l| !trim(l).is_empty()).collect();
    Some(lines.join("\n"))
}

/// A theorem-like environment, proof or solution: its title, label and body.
fn theorem_record(name: &str, body: &str, st: &mut State, ctx: &mut Ctx) -> Theorem {
    let title = optional_arg(body, 0);
    let rest = title.as_ref().map_or(body, |t| &body[t.end..]);
    // its label: the first outside maths, which belongs to the theorem rather than an equation in it
    let spans = math_spans(rest);
    let mut label: Option<String> = None;
    let rest = replace(re!(r"\\label\s*\{([^}]*)\}"), rest, |m| {
        if label.as_ref().is_some_and(|l| !l.is_empty()) || inside(&spans, span(m).0) {
            return g(m, 0).to_owned();
        }
        label = Some(trim(g(m, 1)).to_owned());
        String::new()
    });
    ctx.used.insert(if name == "proof" || name == "solution" {
        name.to_owned()
    } else {
        format!("theorem:{name}")
    });
    Theorem {
        name: name.to_owned(),
        title: title
            .filter(|t| !trim(&t.arg).is_empty())
            .map(|t| piece(st, ctx, &t.arg, false)),
        label: some_label(label),
        body: piece(st, ctx, &rest, true),
    }
}
