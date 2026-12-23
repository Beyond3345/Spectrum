//! The inline constructs (2.8's `inlinePass`): siunitx's quantities, `\hfill`, `\today`,
//! `\pageref`, `\enquote`, `\nocite`, `\Call` and the like, each a token with its Typst text (and
//! its text in maths), or a block token for the page-level commands.

use fancy_regex::Regex;

use super::chemistry::chemistry_typst;
use super::context::Ctx;
use super::re::{self, Caps, all, g, re, replace, rewrite, span, test};
use super::state::{BlockKind, State};
use super::{LOOKS, REFERENCE_NAMES, SIZE_NAMES, TODAY, size_of, typst_colour};
use crate::floats::typst_markup;
use crate::js::{json_string, number, trim};
use crate::latex_read::{
    brace_arg, command_args, inside, key_values, math_spans, optional_arg, typst_length,
};
use crate::units::{si_angle, si_number, si_quantity, si_unit};

fn end(m: &Caps<'_>) -> usize {
    span(m).1
}

pub(crate) fn inline_pass(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let out = units(text, st, ctx);
    let out = spacing(&out, st);
    let out = references(&out, st, ctx);
    let out = plain_lists(&out);
    let out = styled_groups(&out, st, false);
    let out = sizes(&apart(&out), st);
    let out = looks(&out, st);
    let out = colours(&out, st, ctx);
    let out = chemistry(&out, st);
    let out = tidy(&apart(&out));
    page_commands(&out, st, ctx)
}

/// A token straight after a command, `\centering\small`, kept out of the command's name.
fn apart(text: &str) -> String {
    replace(re!(r"(\\[A-Za-z]+?)(?=SPX[A-Z]\d+X)"), text, |m| {
        format!("{} ", g(m, 1))
    })
}

/// siunitx's quantities, each as text and as maths, as the Typst style writes a quantity in prose
/// and in an equation.
fn units(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let spans = math_spans(text);
    rewrite(
        text,
        re!(r"\\(qty|SI|num|unit|si|ang)(?![A-Za-z])"),
        |m, t| {
            let (start, after) = span(m);
            let name = g(m, 1);
            let spec = match name {
                "qty" => "omm",
                "SI" => "omom",
                _ => "om",
            };
            let parsed = command_args(t, after, spec)?;
            if parsed.args.iter().flatten().any(|a| a.contains('#')) {
                return None;
            }
            let a = parsed.get(1);
            let typst = match name {
                "qty" => si_quantity(a, parsed.get(2)).map(|q| (q.text, q.maths)),
                "SI" => si_quantity(a, parsed.get(3)).map(|q| (q.text, q.maths)),
                "num" => si_number(a).map(|n| (n.text, n.maths)),
                "unit" | "si" => si_unit(a)
                    .filter(|u| !u.is_empty())
                    .map(|u| (u.clone(), json_string(&u))),
                _ => si_angle(a)
                    .filter(|angle| !angle.is_empty())
                    .map(|angle| (angle.clone(), format!("#[{angle}]"))),
            };
            let Some((typed, maths)) = typst else {
                let whole = &t[start..parsed.end];
                ctx.note(
                    st,
                    whole,
                    format!("A unit Spectrum does not know was left to pandoc: {whole}"),
                );
                return None;
            };
            let token = st.inline_maths(&typed, &maths);
            let token = if inside(&spans, start) {
                format!("\\text{{{token}}}")
            } else {
                token
            };
            Some((token, parsed.end))
        },
    )
}

/// A command that is one Typst call, with a space either side.
fn simple(text: &str, pattern: &Regex, typst: &str, st: &mut State) -> String {
    rewrite(text, pattern, |m, _| {
        Some((format!(" {} ", st.inline(typst)), end(m)))
    })
}

/// `\hfill`, `\vfill`, the skips, `\today`, `\vspace` and `\rule`.
fn spacing(text: &str, st: &mut State) -> String {
    let out = simple(text, re!(r"[ \t]*\\hfill(?![A-Za-z])[ \t]*"), "#h(1fr)", st);
    let out = simple(&out, re!(r"[ \t]*\\vfill(?![A-Za-z])[ \t]*"), "#v(1fr)", st);
    let out = rewrite(&out, re!(r"\\(big|med|small)skip(?![A-Za-z])"), |m, _| {
        let points = match g(m, 1) {
            "big" => 12,
            "med" => 6,
            _ => 3,
        };
        Some((
            format!(" {} ", st.inline(&format!("#v({points}pt)"))),
            end(m),
        ))
    });
    let out = rewrite(&out, re!(r"\\today(?![A-Za-z])"), |m, _| {
        Some((st.inline(TODAY), end(m)))
    });
    let out = rewrite(&out, re!(r"\\vspace\*?(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        let text = match typst_length(&arg.arg) {
            Some(length) => format!(" {} ", st.inline(&format!("#v({length})"))),
            None => String::new(),
        };
        Some((text, arg.end))
    });
    rewrite(&out, re!(r"\\rule(?![A-Za-z])"), |m, t| {
        let parsed = command_args(t, end(m), "omm")?;
        let text = match typst_length(parsed.get(1)) {
            Some(width) => {
                let stroke = typst_length(parsed.get(2)).unwrap_or_else(|| "0.4pt".to_owned());
                st.inline(&format!("#line(length: {width}, stroke: {stroke})"))
            }
            None => String::new(),
        };
        Some((text, parsed.end))
    })
}

/// `\pageref`, `\enquote`, `\nocite`, `\tnote` and pseudocode's `\Call`.
fn references(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let out = rewrite(text, re!(r"\\pageref\*?(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        let text = if ctx.has_label(trim(&arg.arg)) {
            st.inline(&format!(
                "#ref(<{}>, form: \"page\")",
                ctx.labels.typst(&arg.arg)
            ))
        } else {
            "??".to_owned()
        };
        Some((text, arg.end))
    });
    let out = rewrite(&out, re!(r"\\enquote\*?(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        Some((format!("`{}'", arg.arg), arg.end))
    });
    let out = rewrite(&out, re!(r"\\nocite(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        let keys: Vec<&str> = arg
            .arg
            .split(',')
            .map(trim)
            .filter(|k| !k.is_empty())
            .collect();
        if keys.contains(&"*") {
            ctx.nocite_all = true;
        }
        let cited: Vec<&str> = keys
            .into_iter()
            .filter(|k| *k != "*" && ctx.bib_keys.contains(*k))
            .collect();
        ctx.cites_out.extend(cited.iter().map(|k| (*k).to_owned()));
        let tokens: Vec<String> = cited
            .iter()
            .map(|k| st.inline(&format!("#cite(<{k}>, form: none)")))
            .collect();
        Some((tokens.join(" "), arg.end))
    });
    let out = rewrite(&out, re!(r"\\tnote(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        Some((format!("\\textsuperscript{{{}}}", arg.arg), arg.end))
    });
    let spans = math_spans(&out);
    rewrite(&out, re!(r"\\Call(?![A-Za-z])"), |m, t| {
        let parsed = command_args(t, end(m), "mm")?;
        let name = format!("#smallcaps[{}];", typst_markup(parsed.get(0)));
        let token = st.inline_maths(&name, &name);
        let token = if inside(&spans, span(m).0) {
            format!("\\text{{{token}}}")
        } else {
            token
        };
        Some((format!("{token}({})", parsed.get(1)), parsed.end))
    })
}

/// A size switch on its own sets the text to the end of its group or environment, or of the
/// document; then `\quad`, `\qquad`, `\columnbreak` and `\textbar`. Outside maths only, where
/// Typst's maths has its own.
fn sizes(text: &str, st: &mut State) -> String {
    let spans = math_spans(text);
    let out = rewrite(
        text,
        re!(&format!(r"\\({SIZE_NAMES})(?![A-Za-z])\s*")),
        |m, t| {
            let (start, after) = span(m);
            if inside(&spans, start) {
                return None;
            }
            let scope = scope_end(t, after);
            let points = size_of(g(m, 1)).unwrap_or(0);
            if points == 0 || scope.items {
                return Some((String::new(), after));
            }
            let size = format!("size: {points}pt");
            if scope.end == t.len() {
                return Some((
                    format!("{} ", st.inline(&format!("#set text({size})"))),
                    after,
                ));
            }
            let open = st.inline(&format!("#text({size})["));
            Some((
                format!("{open}{}{}", &t[after..scope.end], st.inline("]")),
                scope.end,
            ))
        },
    );
    let spans = math_spans(&out);
    let out = rewrite(&out, re!(r"\\(q?quad)(?![A-Za-z])\s*"), |m, _| {
        if inside(&spans, span(m).0) {
            return None;
        }
        let space = if g(m, 1) == "quad" {
            "#h(1em)"
        } else {
            "#h(2em)"
        };
        Some((format!(" {} ", st.inline(space)), end(m)))
    });
    let out = simple(
        &out,
        re!(r"[ \t]*\\columnbreak(?![A-Za-z])[ \t]*"),
        "#colbreak()",
        st,
    );
    rewrite(&out, re!(r"\\textbar(?![A-Za-z])(?:\s*\{\})?"), |m, _| {
        Some((st.inline("|"), end(m)))
    })
}

/// Text Typst gives a look of its own: a frame, letter spacing, small capitals, a strike.
fn looks(text: &str, st: &mut State) -> String {
    let spans = math_spans(text);
    rewrite(
        text,
        re!(r"\\(fbox|framebox|so|textls|caps|xout)(?![A-Za-z])"),
        |m, t| {
            let (start, after) = span(m);
            let (name, spec, open) = LOOKS.iter().find(|(name, ..)| *name == g(m, 1))?;
            if inside(&spans, start) {
                return None;
            }
            let parsed = command_args(t, after, spec)?;
            let tracking = parsed.args[0].as_deref().map_or(f64::NAN, re::number);
            let open = if *name == "textls" && tracking != 0.0 && !tracking.is_nan() {
                format!("#text(tracking: {}em)[", number(tracking / 1000.0))
            } else {
                (*open).to_owned()
            };
            let body = parsed.args.last().and_then(Option::as_deref).unwrap_or("");
            Some((
                format!("{}{body}{}", st.inline(&open), st.inline("]")),
                parsed.end,
            ))
        },
    )
}

/// Colour: `\textcolor{red}{x}` red text, `\colorbox{yellow}{x}` on a fill,
/// `\fcolorbox{red}{white}{x}` framed in red on white; a colour Typst cannot be told keeps the
/// words, and the box its frame.
fn colours(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let spans = math_spans(text);
    rewrite(
        text,
        re!(r"\\(textcolor|colorbox|fcolorbox)(?![A-Za-z])"),
        |m, t| {
            let (start, after) = span(m);
            let name = g(m, 1);
            if inside(&spans, start) {
                return None;
            }
            let framed = name == "fcolorbox";
            let parsed = command_args(t, after, if framed { "omomm" } else { "omm" })?;
            let arg = |n: usize| parsed.args.get(n).and_then(Option::as_deref);
            let colour = |spec: usize, model: Option<&str>| {
                typst_colour(arg(spec).unwrap_or(""), model, &ctx.facts.colours)
            };
            let first = colour(1, arg(0));
            let second = framed.then(|| colour(3, arg(2).or(arg(0)))).flatten();
            let body = parsed.args.last().and_then(Option::as_deref).unwrap_or("");
            let whole = &t[start..parsed.end];
            let left_out =
                format!("A colour Spectrum cannot write in Typst was left out of \\{name}.");
            let boxed = |fill: Option<&String>, stroke: Option<String>| {
                let parts: Vec<String> = stroke
                    .into_iter()
                    .chain(fill.map(|f| format!("fill: {f}")))
                    .collect();
                format!(
                    "#box({}, inset: (x: 3pt), outset: (y: 3pt))[",
                    parts.join(", ")
                )
            };
            let open = match (name, &first) {
                ("textcolor", None) => {
                    ctx.note(st, whole, left_out);
                    return Some((body.to_owned(), parsed.end));
                }
                ("textcolor", Some(fill)) => format!("#text(fill: {fill})["),
                ("colorbox", fill) => boxed(
                    fill.as_ref(),
                    fill.is_none().then(|| "stroke: 0.4pt".to_owned()),
                ),
                (_, stroke) => boxed(
                    second.as_ref(),
                    Some(match stroke {
                        Some(stroke) => format!("stroke: 0.4pt + {stroke}"),
                        None => "stroke: 0.4pt".to_owned(),
                    }),
                ),
            };
            if first.is_none() || (framed && second.is_none()) {
                ctx.note(st, whole, left_out);
            }
            Some((
                format!("{}{body}{}", st.inline(&open), st.inline("]")),
                parsed.end,
            ))
        },
    )
}

/// mhchem's `\ce{…}`, in prose and in maths.
fn chemistry(text: &str, st: &mut State) -> String {
    let spans = math_spans(text);
    rewrite(text, re!(r"\\ce(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        let typst = chemistry_typst(&arg.arg)?;
        let token = st.inline(&typst);
        let token = if inside(&spans, span(m).0) {
            format!("\\text{{{token}}}")
        } else {
            token
        };
        Some((token, arg.end))
    })
}

/// What Typst writes itself or has no word for: the name typed before a reference, a thin space
/// before a unit, and the commands that only set LaTeX's layout.
fn tidy(text: &str) -> String {
    let out = replace(
        re!(&format!(r"{REFERENCE_NAMES}(?:~|\s+)\\(ref|eqref)\{{")),
        text,
        |m| format!("\\{}{{", g(m, 1)),
    );
    let out = replace(re!(r"(\d)\\,(?=\s*[A-Za-zµ°%Ω])"), &out, |m| {
        format!("{}~", g(m, 1))
    });
    let out = replace(
        re!(
            r"\\(?:noindent|centering|phantomsection|raggedright|raggedleft|thispagestyle\s*\{[^}]*\}|bibliographystyle\s*\{[^}]*\})(?![A-Za-z])"
        ),
        &out,
        |_| String::new(),
    );
    rewrite(&out, re!(r"\\addcontentsline(?![A-Za-z])"), |m, t| {
        Some((String::new(), command_args(t, end(m), "mmm")?.end))
    })
}

/// The page-level commands, each a block of its own.
fn page_commands(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let out = rewrite(
        text,
        re!(r"\\(?:clearpage|cleardoublepage|newpage|pagebreak)(?![A-Za-z])"),
        |m, _| Some((st.raw("#pagebreak(weak: true)"), end(m))),
    );
    let out = rewrite(
        &out,
        re!(r"\\(maketitle|tableofcontents|listoffigures|listoftables|appendix)(?![A-Za-z])"),
        |m, _| Some((st.block(BlockKind::Page(g(m, 1).to_owned())), end(m))),
    );
    let out = rewrite(&out, re!(r"\\pagenumbering(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        let style = trim(&arg.arg).to_owned();
        Some((st.block(BlockKind::Numbering { style }), arg.end))
    });
    let out = rewrite(&out, re!(r"\\pagestyle(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        let typst = if trim(&arg.arg) == "empty" {
            "#set page(numbering: none)"
        } else {
            ""
        };
        Some((st.raw(typst), arg.end))
    });
    let out = rewrite(&out, re!(r"\\printbibliography(?![A-Za-z])"), |m, t| {
        let options = optional_arg(t, end(m));
        let title = key_values(options.as_ref().map_or("", |o| o.arg.as_str()))
            .get("title")
            .map(str::to_owned);
        Some((
            st.block(BlockKind::Bibliography { title }),
            options.map_or(end(m), |o| o.end),
        ))
    });
    let out = rewrite(&out, re!(r"\\bibliography(?![A-Za-z])"), |m, t| {
        let arg = brace_arg(t, end(m))?;
        Some((st.block(BlockKind::Bibliography { title: None }), arg.end))
    });
    // \import{chapters/}{one}, from the main file's folder, and \subimport, from its own
    let out = rewrite(&out, re!(r"\\(?:sub)?import(?![A-Za-z])\*?"), |m, t| {
        let folder = brace_arg(t, end(m))?;
        let name = brace_arg(t, folder.end)?;
        let path = crate::tex::join(trim(&folder.arg), trim(&name.arg));
        let block = match ctx.include(st, &path) {
            Some(path) => st.block(BlockKind::Include { path }),
            None => st.raw(""),
        };
        Some((block, name.end))
    });
    rewrite(
        &out,
        re!(r"\\(include|input|subfile)(?![A-Za-z])"),
        |m, t| {
            let arg = brace_arg(t, end(m))?;
            let block = match ctx.include(st, trim(&arg.arg)) {
                Some(path) => st.block(BlockKind::Include { path }),
                None => st.raw(""),
            };
            Some((block, arg.end))
        },
    )
}

/// Where the group or environment around from ends: the index of its `}` or `\end`, or text's end
/// at the top level; and whether an `\item` or `&` of its own comes first, which a `#text` around
/// it would split.
struct Scope {
    end: usize,
    items: bool,
}

fn scope_end(text: &str, from: usize) -> Scope {
    let b = text.as_bytes();
    let mut depth = 0i64;
    let mut items = false;
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                let name: &[u8] = {
                    let rest = &b[i + 1..b.len().min(i + 8)];
                    let letters = rest.iter().take_while(|c| c.is_ascii_alphabetic()).count();
                    &rest[..letters]
                };
                if name == b"begin" {
                    depth += 1;
                } else if name == b"end" {
                    depth -= 1;
                    if depth == -1 {
                        return Scope { end: i, items };
                    }
                } else if name == b"item" && depth == 0 {
                    items = true;
                }
                i += 1;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == -1 {
                    return Scope { end: i, items };
                }
            }
            b'&' if depth == 0 => items = true,
            _ => {}
        }
        i += 1;
    }
    Scope {
        end: text.len(),
        items,
    }
}

/// LaTeX's own list environment as itemize, or enumerate when its label counts: its two arguments
/// go, which pandoc would print.
fn plain_lists(text: &str) -> String {
    let mut open: Vec<Option<&str>> = Vec::new();
    rewrite(text, re!(r"\\(begin|end)\s*\{list\}"), |m, t| {
        if g(m, 1) == "end" {
            let kind = open.pop().flatten()?;
            return Some((format!("\\end{{{kind}}}"), end(m)));
        }
        let parsed = command_args(t, end(m), "mm");
        let kind = parsed.as_ref().map(|p| {
            let counts = test(
                re!(r"\\(?:arabic|roman|Roman|alph|Alph|usecounter)(?![A-Za-z])"),
                &format!("{}{}", p.get(0), p.get(1)),
            );
            if counts { "enumerate" } else { "itemize" }
        });
        open.push(kind);
        Some((format!("\\begin{{{}}}", kind?), parsed?.end))
    })
}

/// `(?:\s*\\(?:switch)(?![A-Za-z]))`: one size or style switch.
fn run() -> String {
    format!(r"(?:\s*\\(?:{SIZE_NAMES}|bfseries|itshape|scshape)(?![A-Za-z]))")
}

/// Each group that starts with a size switch, `{\LARGE\bfseries Text\par}`, as
/// `#text(size: 17pt, weight: "bold")[Text]` and a `\par` when it had one. any: a group that
/// starts with `\bfseries` or `\itshape` alone too, as a title page sets them.
pub(crate) fn styled_groups(text: &str, st: &mut State, any: bool) -> String {
    let pattern = if any {
        re!(&format!(r"\{{(?={})", run()))
    } else {
        re!(&format!(
            r"\{{(?={}*?\s*\\(?:{SIZE_NAMES})(?![A-Za-z]))",
            run()
        ))
    };
    rewrite(text, pattern, |m, t| {
        let close = brace_arg(t, span(m).0)?;
        let mut settings: Vec<String> = Vec::new();
        let (mut size, mut weight, mut italic) = (0, false, false);
        let inner = re::replace_first(re!(&format!(r"^{}+\s*", run())), &close.arg, |switches| {
            for cmd in all(re!(r"\\([A-Za-z]+)"), g(switches, 0)) {
                match (g(&cmd, 1), size_of(g(&cmd, 1))) {
                    (_, Some(points)) => size = points,
                    ("bfseries", _) => weight = true,
                    ("itshape", _) => italic = true,
                    _ => {}
                }
            }
            String::new()
        });
        if size > 0 {
            settings.push(format!("size: {size}pt"));
        }
        if weight {
            settings.push("weight: \"bold\"".to_owned());
        }
        if italic {
            settings.push("style: \"italic\"".to_owned());
        }
        let ends = re!(r"\\par(?![A-Za-z])\s*$");
        let par = test(ends, &inner);
        let inner = re::replace_first(ends, &inner, |_| String::new());
        let inner = trim(&inner);
        let styled = if settings.is_empty() {
            inner.to_owned()
        } else {
            let open = st.inline(&format!("#text({})[", settings.join(", ")));
            format!("{open}{inner}{}", st.inline("]"))
        };
        Some((
            format!("{styled}{}", if par || any { "\\par " } else { "" }),
            close.end,
        ))
    })
}
