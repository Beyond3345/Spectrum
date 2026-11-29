//! The pre-pass (2.8's `prepareLatex`): one LaTeX file made ready for pandoc, its listings,
//! pictures, verbatim text and comments held first.

use super::blocks::{block_pass, piece};
use super::context::{Ctx, Picture};
use super::inline::inline_pass;
use super::re::{exec, g, re, replace, replace_first, slice, test};
use super::state::{BlockKind, Listing, Meta, MetaDate, State};
use crate::js::trim;
use crate::latex_read::{
    environments, key_values, mask_comments, optional_arg, splice, without_comments,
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
    let body = match source.find(BEGIN) {
        Some(begin) if main => {
            let end = source.rfind("\\end{document}").unwrap_or(source.len());
            slice(source, begin + BEGIN.len(), end)
        }
        _ => source,
    };
    let body = hold_raw(body, &mut st, ctx);
    let body = hold_verbatim(&body, &mut st);
    let body = comments(&body, &mut st);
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
        let source = &text[env.start..env.end];
        if env.name != "lstlisting" {
            ctx.pictures.push(Picture {
                source: Some(source.to_owned()),
                env: Some(env.name.clone()),
                file: st.file.clone(),
                line: st.line_of(source),
                ..Picture::default()
            });
            return format!("SPXR{}X", ctx.pictures.len() - 1);
        }
        let options = optional_arg(text, env.body_start);
        let start = options.as_ref().map_or(env.body_start, |o| o.end);
        let code = slice(text, start, env.end - "\\end{lstlisting}".len());
        let code = replace_first(re!(r"^[ \t]*\n"), code, |_| String::new());
        let code = replace_first(re!(r"\n[ \t]*$"), &code, |_| String::new());
        let kv = key_values(options.as_ref().map_or("", |o| o.arg.as_str()));
        st.block(BlockKind::Listing(Listing {
            code,
            language: kv
                .get("language")
                .map(str::to_owned)
                .or_else(|| ctx.facts.lst_language.clone())
                .unwrap_or_default(),
            caption_source: kv.get("caption").map(str::to_owned),
            caption: None,
            label: kv.get("label").map(str::to_owned),
        }))
    })
}

/// `\verb`, `\lstinline` and the verbatim environments, kept out of every pass and given back for
/// pandoc.
pub(crate) fn hold_verbatim(text: &str, st: &mut State) -> String {
    let mut hold = |m: &super::re::Caps<'_>| st.hold(g(m, 0));
    let out = replace(
        re!(r"\\begin\{(verbatim\*?|Verbatim)\}[\s\S]*?\\end\{\1\}"),
        text,
        &mut hold,
    );
    let out = replace(
        re!(r"\\(?:verb\*?|lstinline(?:\[[^\]]*\])?)([^\sA-Za-z{])[^\n]*?\1"),
        &out,
        &mut hold,
    );
    replace(
        re!(r"\\lstinline(?:\[[^\]]*\])?\{[^{}\n]*\}"),
        &out,
        &mut hold,
    )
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
