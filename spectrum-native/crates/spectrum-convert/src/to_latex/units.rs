//! Typed quantities, comma-grouped numbers and angles as tokens of their siunitx, in markup and in
//! maths.

use std::sync::LazyLock;

use regex::Regex;

use super::jsre::{fre, re};
use super::state::{Ctx, State};
use crate::js::captures;
use crate::units::{typed_number, typed_unit};

static QUANTITY: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fre(
        r#"(\(?[-+±−]?\d[\d,]*(?:\.\d+)?(?:~±~\d+(?:\.\d+)?\))?|\$[^$]*times\s*10\^\(?-?\d+\)?\$)~([^\s,;:!?\])}"'<]+?)(?=[\s,;:!?\])}"'<]|\.(?:\s|$)|$)"#,
    )
});
static ANGLE: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| fre(r"(?<![\p{L}\p{N}.,~])(\d+(?:\.\d+)?)°(?![\p{L}\p{N}C])"));
static GROUPED: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fre(r"(?<![\p{L}\p{N}.,~\\])(\d{1,3}(?:,\d{3})+(?:\.\d+)?)(?![\p{L}\p{N},~]|\.\d)")
});

/// A piece of the text to swap for a token.
struct Edit {
    start: usize,
    end: usize,
    latex: String,
}

/// The matches of pattern that overlap no edit yet and that make reads as siunitx, as edits.
fn take(
    pattern: &fancy_regex::Regex,
    text: &str,
    edits: &mut Vec<Edit>,
    make: impl Fn(&fancy_regex::Captures<'_, str>) -> Option<String>,
) {
    for m in captures(pattern, text) {
        let Some(whole) = m.get(0) else { continue };
        let (start, end) = (whole.start(), whole.end());
        if edits.iter().any(|e| start < e.end && end > e.start) {
            continue;
        }
        if let Some(latex) = make(&m) {
            edits.push(Edit { start, end, latex });
        }
    }
}

/// Typed quantities, comma-grouped numbers and angles in markup as tokens of their siunitx: each
/// must start in text (prose: where the text is), or be a power of ten in maths before its `~`.
pub(crate) fn units(text: &str, prose: &[(usize, usize)], st: &mut State, ctx: &mut Ctx) -> String {
    let in_prose = |index: usize| prose.iter().any(|&(s, e)| index >= s && index < e);
    let at = |m: &fancy_regex::Captures<'_, str>| m.get(0).map_or(0, |w| w.start());
    let group = |m: &fancy_regex::Captures<'_, str>, n: usize| {
        m.get(n).map_or("", |g| g.as_str()).to_owned()
    };
    let mut edits = Vec::new();
    take(&QUANTITY, text, &mut edits, |m| {
        let (number, unit) = (group(m, 1), group(m, 2));
        if !in_prose(at(m)) && !number.starts_with('$') {
            return None;
        }
        let bare = number.strip_prefix('$').unwrap_or(&number);
        let n = typed_number(bare.strip_suffix('$').unwrap_or(bare))?;
        let u = typed_unit(&unit)?;
        Some(format!("\\qty{{{n}}}{{{u}}}"))
    });
    take(&ANGLE, text, &mut edits, |m| {
        in_prose(at(m)).then(|| format!("\\ang{{{}}}", group(m, 1)))
    });
    take(&GROUPED, text, &mut edits, |m| {
        in_prose(at(m)).then(|| format!("\\num{{{}}}", group(m, 1).replace(',', "")))
    });
    if !edits.is_empty() {
        ctx.units = true;
    }
    edits.sort_by_key(|e| e.start);
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for e in edits {
        out.push_str(&text[last..e.start]);
        out.push_str(&st.inline(e.latex));
        last = e.end;
    }
    out.push_str(&text[last..]);
    out
}

static CONTENT: LazyLock<Regex> = LazyLock::new(|| re(r"#\[([^\]]*)\]"));
static NUMBER_UNIT: LazyLock<Regex> = LazyLock::new(|| re(r"^(.+?)~(.+)$"));
static THIN: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(\()?\s*((?:\(\s*)?(?:plus\.minus\s*)?\d[\d.]*(?:\s*plus\.minus\s*\d[\d.]*)?(?:\s*\))?(?:\s*times\s*10\^\(?-?\d+\)?)?)\s+thin\s+"([^"]+)"\s*(\))?"#,
    )
});

/// Quantities in maths, `4.7 thin "kΩ"` and `#[4.7~kΩ]`, as string tokens: the token is one atom
/// already.
pub(crate) fn maths_units(maths: &str, st: &mut State, ctx: &mut Ctx) -> String {
    let mut unit = |latex: String, ctx: &mut Ctx| {
        ctx.units = true;
        format!("\"{}\"", st.inline(latex))
    };
    let out = CONTENT.replace_all(maths, |m: &regex::Captures<'_>| {
        let inner = &m[1];
        let quantity = NUMBER_UNIT
            .captures(inner)
            .and_then(|q| Some((typed_number(&q[1])?, typed_unit(&q[2])?)));
        match (quantity, typed_number(inner)) {
            (Some((n, u)), _) => unit(format!("\\qty{{{n}}}{{{u}}}"), ctx),
            (None, Some(n)) => unit(format!("\\num{{{n}}}"), ctx),
            (None, None) => m[0].to_owned(),
        }
    });
    // a quantity in brackets of its own, (13 thin "V/µs") / ..., loses them
    THIN.replace_all(&out, |m: &regex::Captures<'_>| {
        let n = typed_number(&m[2].replace("plus.minus", "±"));
        let (Some(n), Some(u)) = (n, typed_unit(&m[3])) else {
            return m[0].to_owned();
        };
        let token = unit(format!("\\qty{{{n}}}{{{u}}}"), ctx);
        let (open, close) = (m.get(1), m.get(4));
        if open.is_some() && close.is_some() {
            token
        } else {
            format!(
                "{}{token}{}",
                open.map_or("", |g| g.as_str()),
                close.map_or("", |g| g.as_str())
            )
        }
    })
    .into_owned()
}
