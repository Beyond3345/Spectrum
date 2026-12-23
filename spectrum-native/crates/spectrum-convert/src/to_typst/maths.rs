//! Maths (2.8's `typstMaths`, `mathLines` and `maths`): TeX maths as Typst maths through
//! tex2typst, after Spectrum's own rules, and a maths node of pandoc's JSON written for Typst.

use serde_json::{Value, json};

use super::ast::raw;
use super::context::Ctx;
use super::facts::Colour;
use super::re::{exec, g, opt, re, replace, rewrite, span, test};
use super::state::State;
use super::{typst_colour, typst_label};
use crate::js::trim;
use crate::latex_read::{brace_arg, optional_arg};
use crate::maths::house_maths;

/// A maths environment's lines, split at `\\` outside braces and nested environments.
fn math_lines(tex: &str) -> Vec<&str> {
    let b = tex.as_bytes();
    let mut lines = Vec::new();
    let mut depth = 0i64;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"\\begin{") {
            depth += 1;
        } else if b[i..].starts_with(b"\\end{") {
            depth -= 1;
        }
        match b[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'\\' => {
                if b.get(i + 1) == Some(&b'\\') && depth == 0 {
                    lines.push(&tex[start..i]);
                    start = i + 2;
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    lines.push(super::re::slice(tex, start, tex.len()));
    let count = lines.len();
    lines
        .into_iter()
        .enumerate()
        .filter(|(i, line)| !trim(line).is_empty() || *i < count - 1)
        .map(|(_, line)| line)
        .collect()
}

/// Where the group or cell a switch at i is in ends: at the `}`, `&`, `\\`, `\end` or `\right`
/// that closes it, or the end.
fn scope_end(tex: &str, i: usize) -> usize {
    let b = tex.as_bytes();
    let mut depth = 0i32;
    let mut k = i;
    while k < b.len() {
        let rest = &b[k..];
        if rest.starts_with(b"\\begin") || rest.starts_with(b"\\left") && !letter(b, k + 5) {
            depth += 1;
        } else if rest.starts_with(b"\\end") || rest.starts_with(b"\\right") && !letter(b, k + 6) {
            if depth == 0 {
                return k;
            }
            depth -= 1;
        }
        match b[k] {
            b'}' | b'&' if depth == 0 => return k,
            b'\\' if depth == 0 && b.get(k + 1) == Some(&b'\\') => return k,
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'\\' => k += 1,
            _ => {}
        }
        k += 1;
    }
    b.len()
}

fn letter(b: &[u8], i: usize) -> bool {
    b.get(i).is_some_and(u8::is_ascii_alphabetic)
}

/// `\color` and `\textcolor` with their colour as Typst has it; one Typst can't have goes, and is
/// named in left.
fn coloured(tex: &str, colours: &[(String, Colour)], left: &mut Vec<String>) -> String {
    rewrite(tex, re!(r"\\(text)?color(?![A-Za-z])"), |m, s| {
        let model = optional_arg(s, span(m).1);
        let spec = brace_arg(s, model.as_ref().map_or(span(m).1, |a| a.end))?;
        let (body, end) = if opt(m, 1).is_some() {
            let body = brace_arg(s, spec.end)?;
            (body.arg, body.end)
        } else {
            let end = scope_end(s, spec.end);
            (s[spec.end.min(end)..end].to_owned(), end)
        };
        let body = coloured(&body, colours, left);
        let colour = typst_colour(&spec.arg, model.as_ref().map(|a| a.arg.as_str()), colours);
        Some(match colour {
            Some(colour) => (format!("\\textcolor{{{colour}}}{{{body}}}"), end),
            None => {
                left.push(format!("colour {}", spec.arg));
                (format!("{{{body}}}"), end)
            }
        })
    })
}

/// The LaTeX everyday maths has and tex2typst doesn't read, in the words it does.
fn plain_commands(tex: &str) -> String {
    // sizes, and what prints nothing of its own
    let t = replace(
        re!(
            r"\\(?:[bB]igg?|displaylimits|scriptstyle|scriptscriptstyle|mathstrut|strut|relax|allowbreak|allowdisplaybreaks|ensuremath|math[clr]lap|smash(?:\[[tb]\])?)(?![A-Za-z])"
        ),
        tex,
        |_| " ".to_owned(),
    );
    let t = replace(re!(r"\\[lr]vert(?![A-Za-z])"), &t, |_| "|".to_owned());
    let t = replace(re!(r"\\(?:bm|mathbold)(?![A-Za-z])"), &t, |_| {
        "\\boldsymbol".to_owned()
    });
    let t = replace(re!(r"\\math(?:ds|bbm)(?![A-Za-z])"), &t, |_| {
        "\\mathbb".to_owned()
    });
    let t = replace(re!(r"\\cfrac\s*(?:\[[clr]\])?(?![A-Za-z])"), &t, |_| {
        "\\dfrac".to_owned()
    });
    let t = replace(re!(r"\\stackrel(?![A-Za-z])"), &t, |_| {
        "\\overset".to_owned()
    });
    let t = replace(re!(r"\\negthinspace(?![A-Za-z])"), &t, |_| "\\!".to_owned());
    let t = rewrite(&t, re!(r"\\vphantom(?![A-Za-z])"), |m, s| {
        Some((String::new(), brace_arg(s, span(m).1)?.end))
    });
    let t = rewrite(&t, re!(r"\\tag(\*?)(?![A-Za-z])"), |m, s| {
        let tag = brace_arg(s, span(m).1)?;
        let text = if g(m, 1).is_empty() {
            format!("({})", tag.arg)
        } else {
            tag.arg
        };
        Some((format!("\\qquad\\text{{{text}}}"), tag.end))
    });
    rewrite(
        &t,
        re!(r"\\(mbox|hbox|text(?:normal|rm|up|md|sc|bf|it|sl|sf|tt)|emph)(?![A-Za-z])"),
        |m, s| {
            let text = brace_arg(s, span(m).1)?;
            if text.arg.is_empty() {
                return Some((String::new(), text.end));
            }
            let font = match g(m, 1) {
                "textbf" => "\\mathbf",
                "textit" | "textsl" | "emph" => "\\mathit",
                "textsf" => "\\mathsf",
                "texttt" => "\\mathtt",
                _ => return Some((format!("\\text{{{}}}", text.arg), text.end)),
            };
            Some((format!("{font}{{\\text{{{}}}}}", text.arg), text.end))
        },
    )
}

/// [`read_maths`] in a document that defines no colours.
#[cfg(test)]
pub(crate) fn typst_maths(tex: &str) -> Option<String> {
    read_maths(tex, &[], &mut Vec::new())
}

/// TeX maths as Typst maths through tex2typst, after Spectrum's own rules; None when tex2typst
/// can't read it. colours: the document's own. left: what Typst can't have, for a note.
fn read_maths(tex: &str, colours: &[(String, Colour)], left: &mut Vec<String>) -> Option<String> {
    let t = coloured(&plain_commands(tex), colours, left);
    let t = rewrite(
        &t,
        re!(r"\\x((?:left|right|leftright|Left|Right|Leftright)arrow|mapsto)(?![A-Za-z])"),
        |m, s| {
            let under = optional_arg(s, span(m).1);
            let over = brace_arg(s, under.as_ref().map_or(span(m).1, |a| a.end))?;
            let name = g(m, 1);
            let long = if name.starts_with(char::is_uppercase) {
                format!("\\Long{}", name.to_lowercase())
            } else {
                format!("\\long{name}")
            };
            let mut arrow = format!("\\overset{{{}}}{{{long}}}", over.arg);
            if trim(&over.arg).is_empty() {
                arrow = long;
            }
            if let Some(under) = under.filter(|u| !trim(&u.arg).is_empty()) {
                arrow = format!("\\underset{{{}}}{{{arrow}}}", under.arg);
            }
            Some((arrow, over.end))
        },
    );
    let t = replace(
        re!(r"\\mathop\s*\{\\(?:mathrm|operatorname)\s*\{([^{}]*)\}\}"),
        &t,
        |m| format!("\\operatorname{{{}}}", g(m, 1)),
    );
    let t = replace(re!(r"\\mathrm\s*\{([A-Za-z][A-Za-z ]+)\}"), &t, |m| {
        if trim(g(m, 1)).len() > 1 {
            format!("\\text{{{}}}", g(m, 1))
        } else {
            g(m, 0).to_owned()
        }
    });
    // an upright letter as a subscript is a label (v_d, the drain's), which tex2typst would take
    // for a differential
    let t = replace(
        re!(r"([_^])\s*(?:\{\s*\\mathrm\s*\{([A-Za-z])\}\s*\}|\\mathrm\s*\{([A-Za-z])\})"),
        &t,
        |m| {
            let letter = opt(m, 2).unwrap_or_else(|| g(m, 3));
            format!("{}\\text{{{letter}}}", g(m, 1))
        },
    );
    let t = t
        .replace("\\left\\lVert", "\\left\\|")
        .replace("\\right\\rVert", "\\right\\|");
    let t = replace(re!(r"\\[lr]Vert(?![A-Za-z])"), &t, |_| "\\|".to_owned());
    let t = replace(re!(r"\\(begin|end)\{split\}"), &t, |m| {
        format!("\\{}{{aligned}}", g(m, 1))
    });
    let t = replace(re!(r"\\(?:nonumber|notag)(?![A-Za-z])"), &t, |_| {
        String::new()
    });
    let mut unknown = Vec::new();
    let out = house_maths(trim(&t), &mut unknown)?;
    left.extend(unknown.into_iter().map(|name| format!("\\{name}")));
    let out = replace(re!(r"\s*\n\s*"), &out, |_| " ".to_owned());
    Some(trim(&out).to_owned())
}

/// One line of a display: its TeX without its label, the label, and whether LaTeX numbers it.
struct Line {
    tex: String,
    label: Option<String>,
    numbered: bool,
}

/// Maths as a node: tex2typst's Typst, or pandoc's own maths node when it can't read it. What it
/// holds that Typst can't have is noted.
fn math(tex: &str, block: bool, st: &State, ctx: &mut Ctx) -> Value {
    let mut left = Vec::new();
    let read = read_maths(tex, &ctx.facts.colours, &mut left);
    if read.is_some() && !left.is_empty() {
        left.dedup();
        ctx.note(
            st,
            tex,
            format!(
                "Spectrum has no Typst for {} in this equation; an unknown command is printed as its name, and a colour is left out.",
                left.join(", ")
            ),
        );
    }
    match read {
        Some(typst) if block => raw(&format!("$ {typst} $")),
        Some(typst) => raw(&format!("${typst}$")),
        None => json!({
            "t": "Math",
            "c": [{ "t": if block { "DisplayMath" } else { "InlineMath" } }, tex]
        }),
    }
}

fn labelled(node: Value, group: &[Line]) -> Vec<Value> {
    let mut out = vec![node];
    if let Some(label) = group.iter().find_map(|l| l.label.as_ref()) {
        out.push(raw(&format!(" <{}>", typst_label(label))));
    }
    out
}

/// A maths node: inline maths, a numbered display (an equation, or one line of an align that has
/// several numbers) with its label, or a display Typst leaves unnumbered. tex2typst writes the
/// maths; pandoc does when it can't.
pub(crate) fn maths(display: bool, tex: &str, st: &State, ctx: &mut Ctx) -> Vec<Value> {
    let env = exec(
        re!(
            r"^\s*\\begin\{(equation|align|alignat|gather|multline|flalign|eqnarray)(\*?)\}(?:\{\d+\})?([\s\S]*)\\end\{\1\2\}\s*$"
        ),
        tex,
    );
    let numbered = env.as_ref().is_some_and(|e| g(e, 2).is_empty());
    let name = env.as_ref().map_or("", |e| g(e, 1));
    let body = env.as_ref().map_or(tex, |e| g(e, 3));
    if !display {
        return vec![math(body, false, st, ctx)];
    }
    let multi = env.is_some() && name != "equation";
    let sources = if multi { math_lines(body) } else { vec![body] };
    let label = re!(r"\\label\s*\{([^}]*)\}");
    let lines: Vec<Line> = sources
        .into_iter()
        .map(|line| Line {
            tex: replace(label, line, |_| String::new()),
            label: exec(label, line)
                .map(|m| trim(g(&m, 1)).to_owned())
                .filter(|l| !l.is_empty()),
            numbered: numbered && !test(re!(r"\\(?:nonumber|notag)(?![A-Za-z])"), line),
        })
        .collect();
    let join = |group: &[Line]| {
        if multi {
            let rows: Vec<&str> = group.iter().map(|l| l.tex.as_str()).collect();
            format!("\\begin{{aligned}}{}\\end{{aligned}}", rows.join(" \\\\ "))
        } else {
            group.first().map_or(String::new(), |l| l.tex.clone())
        }
    };
    let count = lines.iter().filter(|l| l.numbered).count();
    if count == 0 {
        return vec![
            raw("#math.equation(block: true, numbering: none, "),
            math(&join(&lines), true, st, ctx),
            raw(")"),
        ];
    }
    ctx.equations = true;
    if count == 1 {
        return labelled(math(&join(&lines), true, st, ctx), &lines);
    }
    // Typst numbers a whole equation, so each numbered line becomes one, with the unnumbered
    // lines before it
    ctx.note(
        st,
        tex,
        format!(
            "An {name} with {count} numbered lines became {count} equations, which Typst numbers one by one; they no longer line up on their & marks."
        ),
    );
    let mut groups: Vec<Vec<Line>> = Vec::new();
    let mut current = Vec::new();
    for line in lines {
        let ends = line.numbered;
        current.push(line);
        if ends {
            groups.push(std::mem::take(&mut current));
        }
    }
    if let Some(last) = groups.last_mut() {
        last.append(&mut current);
    }
    let mut out = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            out.push(raw("\n"));
        }
        out.extend(labelled(math(&join(group), true, st, ctx), group));
    }
    out
}
