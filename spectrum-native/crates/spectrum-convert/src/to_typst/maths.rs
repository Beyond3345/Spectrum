//! Maths (2.8's `typstMaths`, `mathLines` and `maths`): TeX maths as Typst maths through
//! tex2typst, after Spectrum's own rules, and a maths node of pandoc's JSON written for Typst.

use serde_json::{Value, json};

use super::ast::raw;
use super::context::Ctx;
use super::facts::Colour;
use super::re::{all, exec, g, opt, re, replace, rewrite, span, test};
use super::state::State;
use super::typst_colour;
use crate::floats::typst_markup;
use crate::js::{json_string, trim};
use crate::latex_read::{brace_arg, environment_at, optional_arg};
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
        if let Some(colour) = colour {
            return Some((format!("\\textcolor{{{colour}}}{{{body}}}"), end));
        }
        left.push(format!("colour {}", spec.arg));
        Some((format!("{{{body}}}"), end))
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
    let t = case_environments(&t);
    rewrite(
        &t,
        re!(r"\\(mbox|hbox|text(?:normal|rm|up|md|sc|bf|it|sl|sf|tt)?|emph)(?![A-Za-z])"),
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
                _ => "",
            };
            let parts: String = text_parts(&text.arg)
                .into_iter()
                .map(|(maths, part)| match (maths, font) {
                    (true, _) => format!("{{{}}}", plain_commands(part)),
                    (_, "") => format!("\\text{{{}}}", one_font(part)),
                    _ => format!("{font}{{\\text{{{}}}}}", one_font(part)),
                })
                .collect();
            Some((parts, text.end))
        },
    )
}

/// Text without a change of font inside it, which Typst's text in maths can't have.
fn one_font(text: &str) -> String {
    let font = re!(r"\\(?:emph|mbox|hbox|text[a-z]*)\s*\{([^{}]*)\}");
    let mut out = text.to_owned();
    while test(font, &out) {
        out = replace(font, &out, |m| g(m, 1).to_owned());
    }
    out
}

/// Text in maths split at the maths in it, `if $x$ is` or `if \(x\) is`: each part, and whether it
/// is maths.
fn text_parts(text: &str) -> Vec<(bool, &str)> {
    let whole = vec![(false, text)];
    let mut parts = Vec::new();
    let mut from = 0;
    for m in all(re!(r"(?<!\\)\$([^$]+)(?<!\\)\$|\\\(([\s\S]+?)\\\)"), text) {
        let (start, end) = span(&m);
        // a brace half in the text and half in the maths can't be split
        let maths = opt(&m, 1).unwrap_or_else(|| g(&m, 2));
        if maths.matches('{').count() != maths.matches('}').count() {
            return whole;
        }
        parts.push((false, &text[from..start]));
        parts.push((true, opt_slice(text, start, end)));
        from = end;
    }
    parts.push((false, &text[from..]));
    if parts
        .iter()
        .any(|(maths, part)| !maths && part.matches('{').count() != part.matches('}').count())
    {
        return whole;
    }
    parts.retain(|(_, part)| !part.is_empty());
    parts
}

/// The maths between the delimiters of `$x$` or `\(x\)`.
fn opt_slice(text: &str, start: usize, end: usize) -> &str {
    let width = if text[start..].starts_with('$') { 1 } else { 2 };
    &text[start + width..end - width]
}

/// mathtools' cases, which are `cases` in display style or with the brace on the right, and the
/// starred ones whose conditions are text.
fn case_environments(tex: &str) -> String {
    rewrite(tex, re!(r"\\begin\{(d?)(r?)cases(\*?)\}"), |m, s| {
        let (display, right, star) = (g(m, 1), g(m, 2), g(m, 3));
        if display.is_empty() && right.is_empty() && star.is_empty() {
            return None;
        }
        let (start, _) = span(m);
        let env = environment_at(s, start)?;
        let rows: Vec<String> = math_lines(&env.body)
            .into_iter()
            .map(|row| {
                let cells: Vec<String> = cells_of(row)
                    .into_iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        if i > 0 && !star.is_empty() {
                            format!("\\text{{{}}}", trim(cell))
                        } else if display.is_empty() || trim(cell).is_empty() {
                            cell.to_owned()
                        } else {
                            format!("{{\\displaystyle {}}}", case_environments(cell))
                        }
                    })
                    .collect();
                cells.join(" & ")
            })
            .collect();
        let rows = rows.join(" \\\\ ");
        let cases = if right.is_empty() {
            format!("\\begin{{cases}}{rows}\\end{{cases}}")
        } else {
            format!("\\left.\\begin{{array}}{{ll}}{rows}\\end{{array}}\\right\\}}")
        };
        Some((cases, env.end))
    })
}

/// A row's cells, split at each `&` outside braces and environments.
fn cells_of(row: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    loop {
        let end = scope_end(row, from);
        out.push(&row[from..end]);
        if row.as_bytes().get(end) != Some(&b'&') {
            break;
        }
        from = end + 1;
    }
    out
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
    // tex2typst would lose what follows a style that opens a group
    let t = replace(
        re!(r"\{\s*(?=\\(?:display|text)style(?![A-Za-z]))"),
        &t,
        |_| "{{}".to_owned(),
    );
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
    /// What `\tag` prints in the number's place, as Typst.
    tag: Option<String>,
}

/// A line's `\tag` taken out of its TeX, as Typst prints it.
fn take_tag(tex: &str) -> (String, Option<String>) {
    let mut tag = None;
    let rest = rewrite(tex, re!(r"\\tag(\*?)(?![A-Za-z])"), |m, s| {
        let arg = brace_arg(s, span(m).1)?;
        let text = if g(m, 1).is_empty() {
            format!("({})", arg.arg)
        } else {
            arg.arg
        };
        tag = Some(if text.contains(['$', '\\', '{']) {
            let maths = read_maths(&format!("\\text{{{text}}}"), &[], &mut Vec::new());
            maths.map_or_else(|| typst_markup(&text), |maths| format!("${maths}$"))
        } else {
            typst_markup(&text)
        });
        Some((String::new(), arg.end))
    });
    (rest, tag)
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
        None => {
            // between marks, so that what pandoc can't read either is seen: see `unread_maths`
            ctx.pandoc_maths.push((tex.to_owned(), block));
            let kind = if block { "DisplayMath" } else { "InlineMath" };
            json!({ "t": "Span", "c": [["", [], []], [
                raw(&format!("/*SPXM{}*/", ctx.pandoc_maths.len() - 1)),
                { "t": "Math", "c": [{ "t": kind }, tex] },
                raw("/*SPXM*/"),
            ]] })
        }
    }
}

/// The maths pandoc was given: its marks taken out, and an equation pandoc couldn't read, which it
/// writes as text, printed as its LaTeX, with a note.
pub(super) fn unread_maths(typst: &str, st: &State, ctx: &mut Ctx) -> String {
    replace(re!(r"/\*SPXM(\d+)\*/([\s\S]*?)/\*SPXM\*/"), typst, |m| {
        let written = g(m, 2);
        if !trim(written).starts_with("\\$") {
            return written.to_owned();
        }
        let n: usize = g(m, 1).parse().unwrap_or(usize::MAX);
        let Some((tex, block)) = ctx.pandoc_maths.get(n).cloned() else {
            return written.to_owned();
        };
        ctx.note(
            st,
            &tex,
            "Spectrum can’t write this equation in Typst, so its LaTeX is printed as it is.",
        );
        let code = json_string(trim(&tex));
        if block {
            format!("$ #raw({code}) $")
        } else {
            format!("$#raw({code})$")
        }
    })
}

/// A display with its number, or its `\tag`, and its label.
fn numbered_maths(node: Value, group: &[Line], ctx: &Ctx) -> Vec<Value> {
    let tag = group.iter().find_map(|l| l.tag.as_ref());
    let mut out = match tag {
        Some(tag) => vec![
            raw(&format!(
                "#math.equation(block: true, numbering: _ => [{tag}], "
            )),
            node,
            raw(")"),
        ],
        None => vec![node],
    };
    if let Some(label) = group.iter().find_map(|l| l.label.as_ref()) {
        out.push(raw(&format!(" <{}>", ctx.labels.typst(label))));
    }
    if tag.is_some() {
        // a tag takes no number, which Typst counts all the same
        out.push(raw("#counter(math.equation).update(n => n - 1)"));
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
        .map(|line| {
            let (tex, tag) = take_tag(&replace(label, line, |_| String::new()));
            Line {
                tex,
                label: exec(label, line)
                    .map(|m| trim(g(&m, 1)).to_owned())
                    .filter(|l| !l.is_empty()),
                numbered: tag.is_some()
                    || numbered && !test(re!(r"\\(?:nonumber|notag)(?![A-Za-z])"), line),
                tag,
            }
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
        return numbered_maths(math(&join(&lines), true, st, ctx), &lines, ctx);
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
        out.extend(numbered_maths(
            math(&join(group), true, st, ctx),
            group,
            ctx,
        ));
    }
    out
}
