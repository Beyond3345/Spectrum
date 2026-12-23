//! Typst back together (2.8's `assembleTypst`): pandoc's text with the held pieces taken out,
//! each block rendered by the house writers in its token's place, and each inline token's text in
//! its place, in maths or in markup.

use super::TODAY;
use super::context::Ctx;
use super::maths::unread_maths;
use super::re::{g, re, replace, test, utf16_len};
use super::regions::region;
use super::state::{Graphic, Inline, MetaDate, State};
use crate::floats::typst_markup;
use crate::js::trim;
use crate::tex::tidy_lines;
use crate::typst_read::{SyntaxKind, find_all, parse_typst};

/// The held pieces in pandoc's Typst, by number, and the text without them.
fn take_pieces(typst: &str) -> (Vec<Option<String>>, String) {
    let mut pieces: Vec<Option<String>> = Vec::new();
    let text = replace(
        re!(r"(?m)^SPXPIECESTART(\d+)\n([\s\S]*?)^SPXPIECEEND\1$\n?"),
        typst,
        |m| {
            if let Ok(n) = g(m, 1).parse::<usize>()
                && n < 1_000_000
            {
                if pieces.len() <= n {
                    pieces.resize(n + 1, None);
                }
                pieces[n] = Some(trim(g(m, 2)).to_owned());
            }
            String::new()
        },
    );
    (pieces, text)
}

/// pandoc's `#strong[…]` and `#emph[…]` as Typst's own `*…*` and `_…_`, where nothing around them
/// would join in.
fn plain_emphasis(text: &str) -> String {
    // pandoc escapes a semicolon after text, and a minus starting a cell, which Typst then prints
    // as a hyphen
    let text = replace(re!(r#"(?<=['"\p{L}\p{N}.,])\\;"#), text, |_| ";".to_owned());
    let text = replace(re!(r"\\-(?=\d)"), &text, |_| "-".to_owned());
    let emphasis = |part: &str| {
        let part = replace(
            re!(r"(?m)(^|[^\p{L}\p{N}\\])#strong\[([^\[\]#*_\n\\$`]+)\](?![\p{L}\p{N}(])"),
            part,
            |m| format!("{}*{}*", g(m, 1), g(m, 2)),
        );
        replace(
            re!(r"(?m)(^|[^\p{L}\p{N}\\])#emph\[([^\[\]#*_\n\\$`]+)\](?![\p{L}\p{N}(])"),
            &part,
            |m| format!("{}_{}_", g(m, 1), g(m, 2)),
        )
    };
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for code in re!(r"```[\s\S]*?```|`[^`\n]*`")
        .find_iter(&text)
        .map_while(Result::ok)
    {
        out.push_str(&emphasis(&text[last..code.start()]));
        out.push_str(code.as_str());
        last = code.end();
    }
    out.push_str(&emphasis(&text[last..]));
    out
}

/// text with each line after the first indented by indent.
pub(super) fn indent_rest(text: &str, indent: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            if i > 0 && !line.is_empty() {
                format!("{indent}{line}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    lines.join("\n")
}

/// One file's Typst being put together: pandoc's pieces, and the state and context the writers
/// read and mark.
pub(super) struct Assembler<'a> {
    pub pieces: Vec<Option<String>>,
    pub st: &'a State,
    pub ctx: &'a mut Ctx,
}

impl Assembler<'_> {
    /// A piece's Typst, its own blocks rendered; "" for none.
    pub(super) fn piece_text(&mut self, n: Option<usize>) -> String {
        let Some(n) = n else {
            return String::new();
        };
        let piece = self.pieces.get(n).cloned().flatten().unwrap_or_default();
        self.resolve(&plain_emphasis(&piece))
    }

    fn resolve(&mut self, source: &str) -> String {
        let out = replace(re!(r"(?m)^(.*?)SPXB(\d+)X"), source, |m| {
            let before = g(m, 1);
            let Some(n) = g(m, 2)
                .parse::<usize>()
                .ok()
                .filter(|n| *n < self.st.blocks.len())
            else {
                return g(m, 0).to_owned();
            };
            let rendered = self.render_block(n);
            let marked = region(n, rendered, self.st, self.ctx);
            let resolved = self.resolve(&marked);
            format!(
                "{before}{}",
                indent_rest(&resolved, &" ".repeat(utf16_len(before)))
            )
        });
        // a picture on its own, outside a figure
        replace(re!(r"SPXR(\d+)X"), &out, |m| {
            let picture = Graphic::Picture {
                n: g(m, 1).parse().unwrap_or(usize::MAX),
                size: None,
            };
            format!("#box({})", self.picture_image(&picture, None))
        })
    }

    fn inline(&self, n: &str) -> Option<&Inline> {
        self.st.inlines.get(n.parse::<usize>().ok()?)
    }

    /// Each inline token's text in its place, and each comment a line of its own.
    fn finish(&self, source: &str) -> String {
        let mut out = source.to_owned();
        for _ in 0..3 {
            if !test(re!(r"SPXI\d+X"), &out) {
                break;
            }
            // a quantity in maths is several atoms, so a fraction or power around it takes it in
            // brackets (a fraction's vanish)
            let quoted = replace(re!(r#"(/\s*)?"SPXI(\d+)X"(\s*[/^_])?"#), &out, |m| {
                let Some(inline) = self.inline(g(m, 2)) else {
                    return g(m, 0).to_owned();
                };
                let (before, after, maths) = (g(m, 1), g(m, 3), &inline.maths);
                if (!before.is_empty() || !after.is_empty()) && test(re!(r"\s"), maths) {
                    format!("{before}({maths}){after}")
                } else {
                    format!("{before}{maths}{after}")
                }
            });
            out = replace(re!(r"SPXI(\d+)X"), &quoted, |m| {
                self.inline(g(m, 1))
                    .map_or_else(|| g(m, 0).to_owned(), |inline| inline.text.clone())
            });
        }
        replace(re!(r"([^\n]*?)[ \t]*SPXC(\d+)X[ \t]*([^\n]*)"), &out, |m| {
            let Some(comment) = g(m, 2)
                .parse::<usize>()
                .ok()
                .and_then(|n| self.st.comments.get(n))
            else {
                return g(m, 0).to_owned();
            };
            let lines: Vec<&str> = [g(m, 1), comment.as_str(), g(m, 3)]
                .into_iter()
                .filter(|s| !trim(s).is_empty())
                .collect();
            lines.join("\n")
        })
    }
}

/// The file's Typst: pandoc's text with the held pieces taken out, each block rendered by the
/// house writers in its token's place, and each inline token's text in its place.
pub(crate) fn assemble_typst(typst: &str, st: &State, ctx: &mut Ctx) -> String {
    let (pieces, text) = take_pieces(&unread_maths(typst, st, ctx));
    let mut a = Assembler { pieces, st, ctx };
    // the title block's text, which \maketitle and the preamble's #set document print
    if let Some(meta) = st.meta {
        let mut one = |n: usize| {
            let text = a.piece_text(Some(n));
            trim(&a.finish(&text)).to_owned()
        };
        let title = meta.title.map(&mut one);
        let author = meta.author.map(&mut one);
        let date = match meta.date {
            MetaDate::Today => Some(TODAY.to_owned()),
            MetaDate::None => None,
            MetaDate::Piece(n) => Some(one(n)),
        };
        a.ctx.title_text = title.or_else(|| {
            let pdf = a.ctx.facts.pdf_title.as_deref().filter(|t| !t.is_empty())?;
            Some(typst_markup(pdf))
        });
        a.ctx.author_text = author;
        a.ctx.date_text = date;
    }
    let resolved = a.resolve(&plain_emphasis(&text));
    let out = a.finish(&resolved);
    // a #set page starts its own page, so the \clearpage before new numbering goes
    let out = replace(
        re!(r"(?m)^#pagebreak\(weak: true\)\n+(?=#set page\(numbering: )"),
        &out,
        |_| String::new(),
    );
    let out = tidy_lines(&out, |text| {
        let root = parse_typst(text);
        find_all(&root, &mut |n, _| n.is(SyntaxKind::Raw))
            .iter()
            .map(|code| (code.start, code.end))
            .collect()
    });
    format!("{}\n", trim(&out))
}
