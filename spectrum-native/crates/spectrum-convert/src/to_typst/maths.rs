//! Maths (2.8's `typstMaths`, `mathLines` and `maths`): TeX maths as Typst maths through
//! tex2typst, after Spectrum's own rules, and a maths node of pandoc's JSON written for Typst.

use serde_json::{Value, json};

use super::ast::raw;
use super::context::Ctx;
use super::re::{exec, g, opt, re, replace, rewrite, span, test};
use super::state::State;
use super::typst_label;
use crate::js::trim;
use crate::latex_read::brace_arg;
use crate::maths::tex2typst;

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

/// TeX maths as Typst maths through tex2typst, after Spectrum's own rules; None when tex2typst
/// can't read it.
pub(crate) fn typst_maths(tex: &str) -> Option<String> {
    let t = rewrite(tex, re!(r"\\x(right|left)arrow(?![A-Za-z])"), |m, s| {
        let arg = brace_arg(s, span(m).1)?;
        Some((
            format!("\\overset{{{}}}{{\\long{}arrow}}", arg.arg, g(m, 1)),
            arg.end,
        ))
    });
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
    let out = tex2typst(trim(&t))?;
    let out = replace(re!(r"\s*\n\s*"), &out, |_| " ".to_owned());
    let out = replace(re!(r"\bcoloneqq\b"), trim(&out), |_| ":=".to_owned());
    Some(replace(re!(r"\beqqcolon\b"), &out, |_| "=:".to_owned()))
}

/// One line of a display: its TeX without its label, the label, and whether LaTeX numbers it.
struct Line {
    tex: String,
    label: Option<String>,
    numbered: bool,
}

/// Maths as a node: tex2typst's Typst, or pandoc's own maths node when it can't read it.
fn math(tex: &str, block: bool) -> Value {
    match typst_maths(tex) {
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
        return vec![math(body, false)];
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
            math(&join(&lines), true),
            raw(")"),
        ];
    }
    ctx.equations = true;
    if count == 1 {
        return labelled(math(&join(&lines), true), &lines);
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
        out.extend(labelled(math(&join(group), true), group));
    }
    out
}
