//! The regions of a LaTeX document the rules could not place well (the LaTeX to Typst half of
//! 2.8's `regions.js`): a title page beyond the title page rule and an approximated table, as the
//! writers render them; an unknown environment, a paragraph with an unknown command and a CV
//! header, marked in pandoc's input.

use super::context::Ctx;
use super::re::{all, g, js, re, replace, test};
use super::state::{BlockKind, RegionSource, State};
use crate::js::trim;
use crate::latex_read::{Env, command_args, environments, line_at, mask_comments};
use crate::regions::{Format, REGION_LINES, marker_line, new_region};

const BEGIN: &str = "\\begin{document}";
const TABULARS: [(&str, &str); 4] = [
    ("tabular", "om"),
    ("tabular*", "mom"),
    ("tabularx", "mm"),
    ("xltabular", "omm"),
];

/// A LaTeX table the rules approximated: vertical or old-style rules, colour, a cell over several
/// rows (centred in LaTeX, at the top in Typst), trimmed partial rules, or more than one tabular
/// under a caption.
fn approximated_latex(original: &str) -> bool {
    let tabulars = environments(original, &TABULARS.map(|(name, _)| name));
    if tabulars.len() > 1
        || test(
            re!(
                r"\\(?:hline|cline|vline|rowcolor|cellcolor|columncolor|arrayrulecolor|multirow)(?![A-Za-z])|\\cmidrule\s*\("
            ),
            original,
        )
    {
        return true;
    }
    tabulars.iter().any(|t| {
        let spec = TABULARS
            .iter()
            .find(|(name, _)| *name == t.name)
            .map_or("om", |(_, spec)| spec);
        command_args(&t.body, 0, spec)
            .and_then(|a| a.args.last().cloned().flatten())
            .is_some_and(|columns| columns.contains('|'))
    })
}

/// The k-th of a file's held records of one kind is the k-th such environment in its source,
/// comments blanked: the pre-pass holds them in document order. (original, line), or None.
fn latex_original(n: usize, st: &State, from: RegionSource) -> Option<(String, usize)> {
    let kind = st.blocks[n].name();
    let k = st.blocks[..n].iter().filter(|b| b.name() == kind).count();
    let &(start, end) = st.environments_of(from).get(k)?;
    Some((st.source[start..end].to_owned(), line_at(&st.source, start)))
}

/// The kind of region a held record makes, with its original and line, or None when the rules
/// wrote it exactly.
fn flagged(n: usize, st: &State) -> Option<(&'static str, String, usize)> {
    match &st.blocks[n] {
        BlockKind::Titlepage { .. } => {
            let (original, line) = latex_original(n, st, RegionSource::Titlepage)?;
            let body = replace(
                re!(r"\\(?:begin|end)\s*\{(?:titlepage|center)\}"),
                &mask_comments(&original),
                |_| String::new(),
            );
            // what the title page rule writes itself; any other command in a title page is beyond it
            let rule = re!(
                r"^(?:vspace|vfill|par|centering|tiny|scriptsize|footnotesize|small|normalsize|large|Large|LARGE|huge|Huge|bfseries|itshape|scshape|today|newline|null|noindent|thispagestyle|textbf|textit|emph)$"
            );
            all(re!(r"\\([A-Za-z]+)"), &body)
                .iter()
                .any(|m| !test(rule, g(m, 1)))
                .then_some(("titlepage", original, line))
        }
        BlockKind::Algorithm(algorithm) if algorithm.source.is_some() => {
            let (original, line) = latex_original(n, st, RegionSource::Algorithm)?;
            Some(("unknown-environment", original, line))
        }
        BlockKind::Table(_) => {
            let (original, line) = latex_original(n, st, RegionSource::Table)?;
            approximated_latex(&mask_comments(&original)).then_some((
                "table-layout",
                original,
                line,
            ))
        }
        _ => None,
    }
}

/// A held record's Typst, between region markers when the rules only approximated it.
pub(super) fn region(n: usize, text: String, st: &State, ctx: &mut Ctx) -> String {
    let Some((kind, original, line)) = flagged(n, st) else {
        return text;
    };
    let id = new_region(&mut ctx.regions, kind, &st.file, Some(line), original);
    format!(
        "{}\n{text}\n{}",
        marker_line(Format::Typst, &id, Some(kind)),
        marker_line(Format::Typst, &id, None)
    )
}

/// A stretch of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
}

impl From<&Env> for Span {
    fn from(env: &Env) -> Self {
        Self {
            start: env.start,
            end: env.end,
        }
    }
}

fn env_spans(text: &str, name: &str) -> Vec<Span> {
    environments(text, &[name]).iter().map(Span::from).collect()
}

/// The paragraphs of text: each run of lines between blank lines, without the space around it.
fn paragraphs(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut last = 0;
    let mut breaks: Vec<(usize, usize)> = re!(r"\n[ \t]*\n")
        .find_iter(text)
        .map_while(Result::ok)
        .map(|m| (m.start(), m.end()))
        .collect();
    breaks.push((text.len(), text.len()));
    for (start, end) in breaks {
        let part = &text[last..start];
        let lead = part.len() - part.trim_start_matches(crate::js::is_space).len();
        if !trim(part).is_empty() {
            out.push(Span {
                start: last + lead,
                end: last + part.trim_end_matches(crate::js::is_space).len(),
            });
        }
        last = end;
    }
    out
}

/// Each pair of minipages side by side, with only `\hfill` (or the pre-pass's token for it) or
/// space between them.
fn minipage_pairs(text: &str) -> Vec<Span> {
    let masked = mask_comments(text);
    let pages = environments(&masked, &["minipage"]);
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < pages.len() {
        if test(
            re!(r"^\s*(?:\\hfill|\\quad|~|SPXI\d+X)?\s*$"),
            &masked[pages[i].end..pages[i + 1].start],
        ) {
            out.push(Span {
                start: pages[i].start,
                end: pages[i + 1].end,
            });
            i += 1;
        }
        i += 1;
    }
    out
}

/// A span of pandoc's input to mark, with its original's span in the source.
struct Marked {
    span: Span,
    kind: &'static str,
    todo: Option<String>,
    at: Span,
}

fn pair(
    spans: &mut Vec<Marked>,
    here: &[Span],
    there: &[Span],
    kind: &'static str,
    todo: Option<&str>,
) {
    for (span, at) in here.iter().zip(there) {
        spans.push(Marked {
            span: *span,
            kind,
            todo: todo.map(str::to_owned),
            at: *at,
        });
    }
}

/// A paragraph that uses a command, whose environments open and close inside it, holding no
/// construct of the pre-pass.
fn plain_uses(uses: &fancy_regex::Regex, text: &str, p: Span) -> bool {
    let t = &text[p.start..p.end];
    let count = |pattern: &fancy_regex::Regex| pattern.find_iter(t).map_while(Result::ok).count();
    test(uses, t)
        && !test(re!(r"SPXB\d+X"), t)
        && count(re!(r"\\begin\s*\{")) == count(re!(r"\\end\s*\{"))
}

/// The spans of body to mark: each unknown environment, each paragraph with an unknown command,
/// each of the document's own environments and each pair of minipages side by side.
fn marked_spans(
    body: &str,
    source: &str,
    detected: &[(String, Vec<String>)],
    macros: &str,
) -> Vec<Marked> {
    let mut spans = Vec::new();
    for (name, _) in detected {
        if let Some(env) = name
            .strip_prefix("begin{")
            .and_then(|n| n.strip_suffix('}'))
        {
            pair(
                &mut spans,
                &env_spans(body, env),
                &env_spans(source, env),
                "unknown-environment",
                Some(&format!(
                    "The environment {env} is not one Spectrum knows; its text was kept as plain paragraphs."
                )),
            );
            continue;
        }
        let uses = js(&format!(r"\\{}(?![A-Za-z@])", fancy_regex::escape(name)));
        let plain = |text: &str| -> Vec<Span> {
            paragraphs(text)
                .into_iter()
                .filter(|p| plain_uses(&uses, text, *p))
                .collect()
        };
        pair(
            &mut spans,
            &plain(body),
            &plain(source),
            "unknown-command",
            Some(&format!(
                "\\{name} is not a command Spectrum knows; check this paragraph."
            )),
        );
    }
    // the document's own environments, which pandoc expands but often not as they look
    let mut own: Vec<String> = Vec::new();
    for m in all(re!(r"\\(?:re)?newenvironment\s*\{([^}]+)\}"), macros) {
        let env = trim(g(&m, 1)).to_owned();
        if !own.contains(&env) {
            own.push(env);
        }
    }
    for env in own {
        if detected
            .iter()
            .any(|(name, _)| *name == format!("begin{{{env}}}"))
        {
            continue;
        }
        pair(
            &mut spans,
            &env_spans(body, &env),
            &env_spans(source, &env),
            "unknown-environment",
            Some(&format!(
                "The environment {env} is defined by this document; check how its text came out."
            )),
        );
    }
    let floats = environments(
        source,
        &["figure", "figure*", "table", "table*", "titlepage"],
    );
    let free: Vec<Span> = minipage_pairs(source)
        .into_iter()
        .filter(|span| {
            !floats
                .iter()
                .any(|f| span.start >= f.start && span.start < f.end)
        })
        .collect();
    pair(&mut spans, &minipage_pairs(body), &free, "cv-header", None);
    spans
}

/// pandoc's input for one LaTeX file with each unknown environment, each paragraph with an
/// unknown command and each pair of minipages side by side (a CV header) between region markers,
/// held as blocks as the pre-pass holds its own. Only the body is marked, not the pieces after it,
/// whose text goes inside other constructs. detected: pandoc's unknown commands, each name or
/// `begin{name}` with its raw texts.
pub(crate) fn mark_latex_input(
    input: &str,
    detected: &[(String, Vec<String>)],
    st: &mut State,
    ctx: &mut Ctx,
) -> String {
    let Some(from) = input.find(BEGIN).map(|at| at + BEGIN.len()) else {
        return input.to_owned();
    };
    let Some(to) = input
        .find("\\begin{spxpiece")
        .or_else(|| input.rfind("\\end{document}"))
        .filter(|to| *to >= from)
    else {
        return input.to_owned();
    };
    let body = &input[from..to];
    // the source's body, comments blanked, where the k-th of each is the original of the k-th in
    // pandoc's input; from just past \begin{document}, as the input's is, so a paragraph on the
    // line after it is a paragraph in both
    let offset = st.source.find(BEGIN).map_or(0, |at| at + BEGIN.len());
    let source = mask_comments(&st.source[offset..]);
    let mut spans = marked_spans(body, &source, detected, &ctx.facts.macros);
    // of any that overlap, a CV header, then the first; each at most REGION_LINES long in the source
    spans.sort_by_key(|m| (m.kind != "cv-header", m.span.start));
    let mut kept: Vec<(Marked, String)> = Vec::new();
    for marked in spans {
        let original = st.source[offset + marked.at.start..offset + marked.at.end].to_owned();
        let overlaps = kept
            .iter()
            .any(|(k, _)| marked.span.start < k.span.end && k.span.start < marked.span.end);
        if overlaps || original.split('\n').count() > REGION_LINES {
            continue;
        }
        kept.push((marked, original));
    }
    kept.sort_by_key(|(m, _)| m.span.start);
    let mut out = String::new();
    let mut last = 0;
    for (marked, original) in kept {
        let line = line_at(&st.source, offset + marked.at.start);
        let id = new_region(
            &mut ctx.regions,
            marked.kind,
            &st.file,
            Some(line),
            original,
        );
        let mut start = marker_line(Format::Typst, &id, Some(marked.kind));
        if let Some(todo) = &marked.todo {
            start.push_str("\n// TODO(spectrum): ");
            start.push_str(todo);
        }
        out.push_str(&body[last..marked.span.start]);
        out.push_str(&st.raw(start));
        out.push_str(&body[marked.span.start..marked.span.end]);
        out.push_str(&st.raw(marker_line(Format::Typst, &id, None)));
        last = marked.span.end;
    }
    format!("{}{out}{}{}", &input[..from], &body[last..], &input[to..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_typst::prepare_latex;

    #[test]
    fn a_long_document_blanks_its_comments_once() {
        use std::fmt::Write as _;
        // B-168: each table read the whole document again
        let mut source = "\\begin{document}\n".to_owned();
        for i in 0..2000 {
            let _ = writeln!(
                source,
                "\\begin{{tabular}}{{l|l}} a{i} & b \\end{{tabular}} % \\begin{{table}}\n"
            );
        }
        source.push_str("\\end{document}\n");
        let mut ctx = Ctx::default();
        let state = prepare_latex(&source, &mut ctx, "main.tex", true).state;
        let started = std::time::Instant::now();
        for i in 0..state.blocks.len() {
            let (_, original, line) = flagged(i, &state).expect("a table with a rule");
            let table = format!("\\begin{{tabular}}{{l|l}} a{i} & b \\end{{tabular}}");
            assert_eq!((original, line), (table, 2 * i + 2));
        }
        assert_eq!(state.blocks.len(), 2000);
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    }
}
