//! The pre-pass (2.8's `prepareLatex`): one LaTeX file made ready for pandoc, its listings,
//! pictures, verbatim text and comments held first.

use super::blocks::{block_pass, piece};
use super::context::{Ctx, Picture};
use super::counterparts::counterparts;
use super::inline::inline_pass;
use super::re::{exec, g, re, replace_first, rewrite, slice, span, test};
use super::state::{BlockKind, CodeFile, Listing, Meta, MetaDate, State};
use crate::js::trim;
use crate::latex_read::{
    command_args, environments, key_values, literals, mask_comments, optional_arg, splice,
    without_comments,
};

const PICTURES: [&str; 2] = ["tikzpicture", "circuitikz"];
const BEGIN: &str = "\\begin{document}";

/// One file ready for pandoc: its input and the state that puts the held constructs back.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    pub input: String,
    pub state: State,
}

/// One LaTeX file made ready for pandoc. main: the document's main file, whose body is what lies
/// between `\begin{document}` and `\end{document}`; another file (an `\input` or `\include`) is
/// all body.
pub(crate) fn prepare_latex(source: &str, ctx: &mut Ctx, file: &str, main: bool) -> Prepared {
    let mut st = State::new(file, source);
    let text = counterparts(source);
    let body = match text.find(BEGIN) {
        Some(begin) if main => {
            let end = text.rfind("\\end{document}").unwrap_or(text.len());
            slice(&text, begin + BEGIN.len(), end)
        }
        _ => &text,
    };
    // code first: what looks like a picture or a listing in it is neither
    let body = hold_verbatim(body, &mut st);
    let body = hold_raw(&body, &mut st, ctx);
    let body = comments(&body, &mut st);
    let body = code_files(&body, &mut st, ctx);
    let body = inline_pass(&body, &mut st, ctx);
    let body = block_pass(&body, &mut st, ctx);
    for n in 0..st.blocks.len() {
        let BlockKind::Listing(listing) = &mut st.blocks[n] else {
            continue;
        };
        let Some(caption) = listing.caption_source.take() else {
            continue;
        };
        let number = later(&caption, &mut st, ctx);
        if let BlockKind::Listing(listing) = &mut st.blocks[n] {
            listing.caption = Some(number);
        }
    }
    if main {
        let title = ctx.facts.title.clone().map(|t| later(&t, &mut st, ctx));
        let author = ctx.facts.author.clone().map(|a| later(&a, &mut st, ctx));
        let date = match ctx.facts.date.clone() {
            None => MetaDate::Today,
            Some(date) if trim(&date).is_empty() => MetaDate::None,
            Some(date) => MetaDate::Piece(later(&date, &mut st, ctx)),
        };
        st.meta = Some(Meta {
            title,
            author,
            date,
        });
    }
    let held = hold_verbatim(&ctx.facts.macros.clone(), &mut st);
    let macros = inline_pass(&held, &mut st, ctx);
    let pieces: Vec<String> = st
        .pieces
        .iter()
        .enumerate()
        .map(|(n, piece)| format!("\\begin{{spxpiece{n}}}\n{piece}\n\\end{{spxpiece{n}}}"))
        .collect();
    let class = if ctx.facts.report() {
        ctx.facts.klass.as_str()
    } else {
        "article"
    };
    let input = format!(
        "\\documentclass{{{class}}}\n{macros}\n\\begin{{document}}\n{body}\n{}\n\\end{{document}}\n",
        pieces.join("\n")
    );
    Prepared {
        input: st.restore(&input),
        state: st,
    }
}

/// A piece read after the body's passes: a listing's caption, the title block.
fn later(latex: &str, st: &mut State, ctx: &mut Ctx) -> usize {
    let held = hold_verbatim(latex, st);
    let text = inline_pass(&held, st, ctx);
    piece(st, ctx, &text, false)
}

/// Listings and pictures, found where TeX sees them (not in comments) and held with their source
/// as it is: a listing as a block, a picture as a token the figure around it reads (or a picture
/// of its own).
fn hold_raw(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let masked = mask_comments(text);
    let found = environments(&masked, &["lstlisting", PICTURES[0], PICTURES[1]]);
    splice(text, &found, |env| {
        let source = st.restore(&text[env.start..env.end]);
        if env.name != "lstlisting" {
            ctx.pictures.push(Picture {
                line: st.line_of(&source),
                source: Some(source),
                env: Some(env.name.clone()),
                file: st.file.clone(),
                ..Picture::default()
            });
            return format!("SPXR{}X", ctx.pictures.len() - 1);
        }
        let options = optional_arg(&source, "\\begin{lstlisting}".len());
        let start = options
            .as_ref()
            .map_or("\\begin{lstlisting}".len(), |o| o.end);
        let code = slice(&source, start, source.len() - "\\end{lstlisting}".len());
        let code = replace_first(re!(r"^[ \t]*\n"), code, |_| String::new());
        let code = replace_first(re!(r"\n[ \t]*$"), &code, |_| String::new());
        let options = options.map_or(String::new(), |o| o.arg);
        listing(&options, code, None, st, ctx)
    })
}

/// A listing's token: its code, or the file it prints, with its options.
fn listing(
    options: &str,
    code: String,
    file: Option<CodeFile>,
    st: &mut State,
    ctx: &Ctx,
) -> String {
    let kv = key_values(options);
    st.block(BlockKind::Listing(Listing {
        code,
        file,
        language: kv
            .get("language")
            .map(str::to_owned)
            .or_else(|| ctx.facts.lst_language.clone())
            .unwrap_or_default(),
        caption_source: kv.get("caption").map(str::to_owned),
        caption: None,
        label: kv.get("label").map(str::to_owned),
    }))
}

/// Each `\lstinputlisting`, a listing of a file the project has.
fn code_files(text: &str, st: &mut State, ctx: &mut Ctx) -> String {
    rewrite(text, re!(r"\\lstinputlisting(?![A-Za-z])"), |m, t| {
        let args = command_args(t, span(m).1, "om")?;
        let name = trim(args.get(1));
        let Some(path) = ctx.code_file(name) else {
            ctx.note(
                st,
                name,
                format!(
                    "The file {name} whose code the document prints is not in the project, so it was left out."
                ),
            );
            return Some((st.raw(""), args.end));
        };
        let kv = key_values(args.get(0));
        let line = |key: &str| kv.get(key).and_then(|n| n.parse().ok()).filter(|n| *n > 0);
        let file = CodeFile {
            path,
            first: line("firstline"),
            last: line("lastline"),
        };
        Some((
            listing(args.get(0), String::new(), Some(file), st, ctx),
            args.end,
        ))
    })
}

/// Code (but a listing, which is a block) and web addresses, kept out of every pass and given back
/// for pandoc.
pub(crate) fn hold_verbatim(text: &str, st: &mut State) -> String {
    let mut found = literals(text);
    // alltt has commands the passes read
    found.retain(|&(start, _)| {
        !["\\begin{lstlisting}", "\\begin{alltt}"]
            .iter()
            .any(|own| text[start..].starts_with(own))
    });
    splice(text, &found, |&(start, end)| st.hold(&text[start..end]))
}

/// Whether the comment line k stands alone on the side step looks at: the first line that way
/// that isn't a comment is blank, or there is none.
fn lone(lines: &[&str], k: usize, forward: bool) -> bool {
    let mut j = k;
    loop {
        if forward {
            j += 1;
            if j >= lines.len() {
                return true;
            }
        } else {
            if j == 0 {
                return true;
            }
            j -= 1;
        }
        if !test(re!(r"^[ \t]*%"), lines[j]) {
            return trim(lines[j]).is_empty();
        }
    }
}

/// A comment on lines of its own comes over as a `//` comment in its place: between paragraphs as
/// a block, inside one as a line of it, and inside an environment (whose Typst the house writers
/// make whole) just before that environment. Any other comment goes, as it does for TeX.
fn comments(text: &str, st: &mut State) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut depth = 0i64;
    // the output line where the environment around this line began
    let mut opened = 0;
    let mut out: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let whole = exec(re!(r"^[ \t]*%(.*)$"), line);
        let at = depth;
        let count = |pattern: &fancy_regex::Regex| {
            i64::try_from(pattern.find_iter(line).map_while(Result::ok).count()).unwrap_or(0)
        };
        depth += count(re!(r"\\begin\s*\{")) - count(re!(r"\\end\s*\{"));
        if at == 0 && depth > 0 {
            opened = out.len();
        }
        let words = whole
            .as_ref()
            .map(|m| trim(g(m, 1).trim_start_matches('%')))
            .unwrap_or_default();
        if words.is_empty() {
            out.push((*line).to_owned());
        } else if at > 0 {
            let token = st.comment(format!("// {words}"));
            out.insert(opened.min(out.len()), token);
            opened += 1;
        } else if lone(&lines, i, false) || lone(&lines, i, true) {
            out.push(st.raw(format!("// {words}")));
        } else {
            out.push(st.comment(format!("// {words}")));
        }
    }
    without_comments(&out.join("\n"))
}
