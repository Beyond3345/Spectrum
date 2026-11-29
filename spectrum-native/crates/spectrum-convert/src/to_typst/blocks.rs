//! The block constructs (2.8's `blockPass`): the figures, tables, pseudocode, theorems, title
//! page and abstract in text, each held as a block with its pieces.

use super::context::{Ctx, Standalone};
use super::inline::styled_groups;
use super::re::{self, all, exec, g, re, replace, span, test};
use super::state::{
    Algorithm, BlockKind, Figure, Graphic, ImageSize, Layout, Panel, PanelLabels, State, Theorem,
};
use super::tables::table_record;
use super::{command_uses, some_label};
use crate::floats::{FigureSize, SizeMode, typst_markup};
use crate::js::trim;
use crate::latex_read::{
    Env, brace_arg, command_args, environments, inside, key_values, length_mm, math_spans,
    optional_arg, splice,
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
            BlockKind::Algorithm(algorithm_record(&env.body, st, ctx))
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
                    columns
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
    let share = width.and_then(|w| {
        exec(
            re!(r"^(\d*\.?\d*)\s*\\(?:linewidth|textwidth|columnwidth|hsize)$"),
            w,
        )
    });
    if let Some(share) = share {
        let fraction = if g(&share, 1).is_empty() {
            1.0
        } else {
            re::number(g(&share, 1))
        };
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

/// The picture in a figure's or panel's LaTeX: an image, a picture token, or a standalone
/// drawing; or None.
fn graphic_in(text: &str, st: &State, ctx: &mut Ctx) -> Option<Graphic> {
    if let Some(picture) = exec(re!(r"SPXR(\d+)X"), text) {
        return Some(Graphic::Picture {
            n: g(&picture, 1).parse().unwrap_or(usize::MAX),
            size: None,
        });
    }
    if let Some(standalone) = command_in(text, "includestandalone", "om", false) {
        // the drawing's PDF beside it, or the drawing compiled now
        let size = image_size(standalone.arg(0));
        return Some(match ctx.standalone(st, trim(standalone.arg(1))) {
            Standalone::Picture(n) => Graphic::Picture { n, size },
            Standalone::Pdf(path) => Graphic::Standalone {
                path: Some(path),
                size,
            },
            Standalone::Missing => Graphic::Standalone { path: None, size },
        });
    }
    let image = command_in(text, "includegraphics", "om", false)?;
    let size = image_size(image.arg(0));
    let name = trim(image.arg(1));
    if size.as_ref().is_some_and(|s| s.size.trim.is_some()) {
        ctx.note(
            st,
            "\\includegraphics",
            format!("Typst cannot crop an image, so {name} is shown whole. Crop the file itself."),
        );
    }
    Some(Graphic::Image {
        path: ctx.image(st, name),
        size,
    })
}

/// The panels of a figure: each sub-figure's or minipage's picture, caption and label.
fn panels_of(envs: &[Env], st: &mut State, ctx: &mut Ctx) -> Vec<Panel> {
    envs.iter()
        .map(|env| {
            let args = command_args(&env.body, 0, "oom");
            let body = &env.body[args.as_ref().map_or(0, |a| a.end)..];
            let caption = command_in(body, "caption", "om", true);
            Panel {
                graphic: graphic_in(body, st, ctx),
                top: body.contains("\\vtop"),
                centre: args.as_ref().is_some_and(|a| trim(a.get(0)) == "c"),
                caption: caption.map(|c| piece(st, ctx, c.arg(1), false)),
                label: some_label(label_in(body)),
            }
        })
        .collect()
}

/// How many panels the first row has: a new row starts after `\par`, a blank line or `\\`.
fn first_row(inner: &str, envs: &[Env]) -> usize {
    let mut count = 1;
    for pair in envs.windows(2) {
        if test(
            re!(r"\\par\b|\n[ \t]*\n|\\\\"),
            re::slice(inner, pair[0].end, pair[1].start),
        ) {
            break;
        }
        count += 1;
    }
    count
}

/// A figure: one picture, sub-figures (a), (b), side-by-side figures or pictures under one
/// caption, or any content.
fn figure_record(body: &str, st: &mut State, ctx: &mut Ctx) -> Figure {
    let placement = optional_arg(body, 0);
    let inner = placement.as_ref().map_or(body, |p| &body[p.end..]);
    let subs = environments(inner, &["subfigure"]);
    let minis = if subs.is_empty() {
        environments(inner, &["minipage"])
    } else {
        Vec::new()
    };
    let own = without(inner, if subs.is_empty() { &minis } else { &subs });
    let caption = command_in(&own, "caption", "om", true);
    let figure = |layout: Layout, caption: Option<usize>| Figure {
        placement: placement.as_ref().map_or(String::new(), |p| p.arg.clone()),
        caption,
        label: some_label(label_in(&own)),
        layout,
    };
    let caption = caption.map(|c| piece(st, ctx, c.arg(1), false));
    if !subs.is_empty() {
        let layout = Layout::Panels {
            labels: PanelLabels::Sub,
            panels: panels_of(&subs, st, ctx),
            columns: first_row(inner, &subs),
        };
        return figure(layout, caption);
    }
    if minis.len() > 1 {
        let panels = panels_of(&minis, st, ctx);
        if panels.iter().all(|p| p.graphic.is_some()) {
            let labels = if panels.iter().any(|p| p.caption.is_some()) {
                PanelLabels::Separate
            } else {
                PanelLabels::None
            };
            let layout = Layout::Panels {
                labels,
                panels,
                columns: first_row(inner, &minis),
            };
            return figure(layout, caption);
        }
    }
    if let Some(graphic) = graphic_in(&own, st, ctx) {
        return figure(Layout::Single(graphic), caption);
    }
    // anything else (text, a box) goes in the figure as it is
    let content = replace(
        re!(r"\\caption\s*(?:\[[^\]]*\])?\s*\{(?:[^{}]|\{[^{}]*\})*\}|\\label\s*\{[^}]*\}"),
        &own,
        |_| String::new(),
    );
    let content = piece(st, ctx, &content, true);
    figure(
        Layout::Content {
            content,
            table: false,
        },
        caption,
    )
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
fn algorithm_record(body: &str, st: &mut State, ctx: &mut Ctx) -> Algorithm {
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
    ctx.used.insert("algorithm".to_owned());
    Algorithm {
        placement: placement.map_or(String::new(), |p| p.arg),
        caption: caption.map(|c| piece(st, ctx, c.arg(1), false)),
        label,
        inputs,
        lines,
        numbered: test(
            re!(r"^\s*\[\s*1\s*\]"),
            algorithmic.as_ref().map_or("", |a| a.body.as_str()),
        ),
    }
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
