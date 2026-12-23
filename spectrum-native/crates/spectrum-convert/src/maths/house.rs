//! Spectrum's own rules around the port, which stays byte-exact: what tex2typst writes in a way
//! today's Typst refuses, or that prints another value than the LaTeX does.

use super::tex::{TexNode, TexToken, TexTokenType};
use super::typst::{
    CASES, LEFT_PAREN, MAT, NONE, Options, RIGHT_PAREN, TypstNode, TypstToken, TypstTokenType,
};
use super::{convert, macros, parser, symbol, writer};

use TypstTokenType::{Element, Literal, Symbol, Text};

/// Names Typst has removed or is about to, and everyday commands tex2typst has no name for, as
/// Typst 0.15 writes them. Sorted by name.
const NAMES: &[(&str, &str)] = &[
    ("Box", "square.stroked"),
    ("Diamond", "diamond.stroked"),
    ("alef", "aleph"),
    ("amalg", "⨿"),
    ("blacklozenge", "lozenge.filled"),
    ("blacksquare", "square.filled"),
    ("coloneqq", "colon.eq"),
    ("dag", "dagger"),
    ("ddag", "dagger.double"),
    ("dot.circle", "dot.o"),
    ("dotsb", "dots.h.c"),
    ("dotsc", "dots.h"),
    ("dotsi", "dots.h.c"),
    ("dotsm", "dots.h.c"),
    ("enskip", "space.en"),
    ("enspace", "space.en"),
    ("eqqcolon", "eq.colon"),
    ("eth", "ð"),
    ("gt.tri", "gt.closed"),
    ("gt.tri.eq", "gt.closed.eq"),
    ("gt.tri.eq.not", "gt.closed.eq.not"),
    ("gt.tri.not", "gt.closed.not"),
    ("hslash", "planck"),
    ("iddots", "dots.up"),
    ("impliedby", "arrow.l.double.long"),
    ("join", "bowtie.big"),
    ("join.l", "bowtie.big.l"),
    ("join.l.r", "bowtie.big.l.r"),
    ("join.r", "bowtie.big.r"),
    ("lnot", "not"),
    ("lt.tri", "lt.closed"),
    ("lt.tri.eq", "lt.closed.eq"),
    ("lt.tri.eq.not", "lt.closed.eq.not"),
    ("lt.tri.not", "lt.closed.not"),
    ("medspace", "med"),
    ("minus.circle", "minus.o"),
    ("owns", "in.rev"),
    ("tack.b.double", "tack.bb"),
    ("tack.l.double", "tack.ll"),
    ("tack.r.double", "tack.rr"),
    ("tack.r.double.not", "tack.rr.not"),
    ("tack.t.double", "tack.tt"),
    ("thickapprox", "approx"),
    ("thicksim", "tilde.op"),
    ("thickspace", "thick"),
    ("thinspace", "thin"),
    ("times.circle", "times.o"),
    ("varkappa", "kappa.alt"),
    ("wp", "℘"),
];

/// Commands without a symbol of their own that Typst knows by the same name.
const SAME_NAME: &[&str] = &[
    "AA", "L", "O", "Pr", "arccos", "arcsin", "arctan", "arg", "beth", "bowtie", "cosh", "coth",
    "csch", "ctg", "daleth", "deg", "degree", "det", "digamma", "dim", "exp", "gcd", "gimel",
    "hom", "i", "id", "im", "inf", "j", "ker", "l", "lg", "liminf", "limsup", "lozenge", "max",
    "min", "o", "sech", "sinh", "square", "sup", "tanh", "tg", "tr",
];

/// Commands of one argument, which tex2typst leaves as a word beside it, and their Typst function.
const CALLS: &[(&str, &str)] = &[
    ("abs", "abs"),
    ("acute", "acute"),
    ("bcancel", "cancel"),
    ("boxed", "#box"),
    ("breve", "breve"),
    ("check", "caron"),
    ("grave", "grave"),
    ("hphantom", "#hide"),
    ("mathring", "circle"),
    ("middle", "mid"),
    ("norm", "norm"),
    ("overbracket", "overbracket"),
    ("phantom", "#hide"),
    ("bracket.b", "underbracket"),
    ("xcancel", "cancel"),
];

/// What acts on the operator before it, and the rule of a table, which the passes below read.
const PLACED: &[&str] = &["limits", "nolimits", "hline"];

/// The symbols Typst has a struck-out form of (`eq.not`); any other is struck out with `cancel`.
const NEGATED: &[&str] = &[
    "approx",
    "arrow",
    "arrow.l",
    "arrow.l.double",
    "arrow.l.r",
    "arrow.l.r.double",
    "arrow.r",
    "arrow.r.double",
    "asymp",
    "backslash",
    "divides",
    "eq",
    "equiv",
    "exists",
    "forces",
    "gt",
    "gt.eq",
    "gt.lt",
    "gt.tilde",
    "in",
    "in.rev",
    "lt",
    "lt.eq",
    "lt.gt",
    "lt.tilde",
    "parallel",
    "prec",
    "prec.curly.eq",
    "prec.eq",
    "subset",
    "subset.eq",
    "subset.eq.sq",
    "subset.sq",
    "succ",
    "succ.curly.eq",
    "succ.eq",
    "supset",
    "supset.eq",
    "supset.eq.sq",
    "supset.sq",
    "tack.r",
    "tilde",
    "tilde.eq",
    "tilde.equiv",
];

/// An empty string, which scripts can go on. (The writer drops a token with no text.)
const NOTHING: TypstToken = TypstToken::new(Symbol, "\"\"");

/// TeX maths as Typst maths that compiles and keeps its value; None where tex2typst throws. A
/// command nothing here knows is printed as a word, and named in `unknown`.
pub(crate) fn house_maths(tex: &str, unknown: &mut Vec<String>) -> Option<String> {
    // tex2typst halves a character past U+FFFF, such as the letter 𝑥, so a private one stands in
    let mut wide: Vec<char> = Vec::new();
    let tex: String = tex
        .chars()
        .map(|c| {
            if c.len_utf16() == 1 {
                return c;
            }
            let n = wide.iter().position(|w| *w == c).unwrap_or_else(|| {
                wide.push(c);
                wide.len() - 1
            });
            stand_in(n).unwrap_or(c)
        })
        .collect();
    let mut tree = macros::expand_predefined_macros(parser::parse_tex(&tex)?)?;
    name_unknown(&mut tree, unknown);
    let written = writer::write(&tidy(convert::convert(&tree)?, false))?;
    Some(
        written
            .chars()
            .map(|c| {
                let n = (c as usize).checked_sub(STAND_INS as usize);
                n.and_then(|n| wide.get(n).copied()).unwrap_or(c)
            })
            .collect(),
    )
}

const STAND_INS: char = '\u{E000}';

fn stand_in(n: usize) -> Option<char> {
    let n = u32::try_from(n).ok().filter(|n| *n < 0x1900)?;
    char::from_u32(STAND_INS as u32 + n)
}

fn is_known(name: &str) -> bool {
    symbol(name).is_some()
        || SAME_NAME.contains(&name)
        || PLACED.contains(&name)
        || CALLS.iter().any(|(n, _)| *n == name)
        || NAMES.iter().any(|(n, _)| *n == name)
}

/// Each command nothing knows as a word in the maths, which Typst would take for a variable.
fn name_unknown(node: &mut TexNode, unknown: &mut Vec<String>) {
    match node {
        TexNode::Terminal(head) => {
            let name = head.value.trim_start_matches('\\');
            if head.ty == TexTokenType::Command && !is_known(name) {
                let name = name.to_owned();
                if !unknown.contains(&name) {
                    unknown.push(name.clone());
                }
                *node = TexNode::Text(TexToken::new(TexTokenType::Literal, name));
            }
        }
        TexNode::Text(_) => {}
        TexNode::Group(items) => items.iter_mut().for_each(|n| name_unknown(n, unknown)),
        TexNode::SupSub { base, sup, sub } => {
            for part in [Some(base), sup.as_mut(), sub.as_mut()]
                .into_iter()
                .flatten()
            {
                name_unknown(part, unknown);
            }
        }
        TexNode::FuncCall { args, data, .. } => {
            for part in args.iter_mut().chain(data.as_deref_mut()) {
                name_unknown(part, unknown);
            }
        }
        TexNode::LeftRight { body, .. } => name_unknown(body, unknown),
        TexNode::BeginEnd { matrix, .. } => {
            for cell in matrix.iter_mut().flatten() {
                name_unknown(cell, unknown);
            }
        }
    }
}

fn is_word(node: &TypstNode, words: &[&str]) -> bool {
    matches!(node, TypstNode::Terminal(t) if t.ty == Symbol && words.contains(&t.value.as_ref()))
}

fn is_element(node: &TypstNode, marks: &[&str]) -> bool {
    matches!(node, TypstNode::Terminal(t) if t.ty == Element && marks.contains(&t.value.as_ref()))
}

/// A tree of the port's by the rules above. call: inside a function's brackets, where a `;` would
/// start another row.
fn tidy(node: TypstNode, call: bool) -> TypstNode {
    let all = |nodes: Vec<TypstNode>, call| -> Vec<TypstNode> {
        nodes.into_iter().map(|n| tidy(n, call)).collect()
    };
    match node {
        TypstNode::Terminal(token) => terminal(token, call),
        TypstNode::Group(items) => TypstNode::Group(all(placed(items), call)),
        TypstNode::Supsub { base, sup, sub } => {
            let script = |part: Option<Box<TypstNode>>| {
                part.map(|part| Box::new(whole_script(tidy(*part, call))))
            };
            TypstNode::Supsub {
                base: Box::new(whole_base(tidy(*base, call))),
                sup: script(sup),
                sub: script(sub),
            }
        }
        TypstNode::FuncCall {
            head,
            args,
            options,
        } => TypstNode::FuncCall {
            head,
            args: all(args, true),
            options,
        },
        TypstNode::Fraction(args) => TypstNode::Fraction(all(args, call)),
        TypstNode::Leftright {
            lr,
            body,
            left,
            right,
        } => TypstNode::Leftright {
            lr,
            body: Box::new(tidy(*body, call || lr)),
            left,
            right,
        },
        TypstNode::MatrixLike {
            head,
            matrix,
            options,
        } => ruled(head, matrix, options, call),
        TypstNode::MarkupFunc {
            head,
            fragments,
            options,
        } => TypstNode::MarkupFunc {
            head,
            fragments: all(fragments, false),
            options,
        },
    }
}

fn terminal(token: TypstToken, call: bool) -> TypstNode {
    let value = token.value.as_ref();
    match token.ty {
        // a string's own marks, and the spaces TeX types in one
        Text => {
            let mut text = value.to_owned();
            for space in ["\\,", "\\:", "\\;", "\\ ", "~"] {
                text = text.replace(space, " ");
            }
            TypstToken::owned(Text, text.replace('\\', "\\\\").replace('"', "\\\"")).node()
        }
        Element if value == ";" && call => TypstToken::new(Symbol, "semi").node(),
        // one with nothing before or after it to act on
        Symbol if PLACED.contains(&value) || CALLS.iter().any(|(n, _)| *n == value) => {
            NOTHING.node()
        }
        Symbol if matches!(value, "#LaTeX" | "#TeX") => {
            TypstToken::owned(Text, value.replace('#', "")).node()
        }
        Symbol => {
            if let Some((_, name)) = NAMES.iter().find(|(old, _)| *old == value) {
                return TypstToken::new(Symbol, name).node();
            }
            // \not X that the port wrote X.not; the table's own names are right as they are
            match value.strip_suffix(".not") {
                Some(name) if !NEGATED.contains(&name) && !is_table_value(value) => {
                    let name = TypstToken::owned(Symbol, name.to_owned());
                    TypstNode::func("cancel", vec![terminal(name, call)])
                }
                _ => token.node(),
            }
        }
        _ => token.node(),
    }
}

fn is_table_value(value: &str) -> bool {
    [super::symbols_a::FIRST, super::symbols_b::SECOND]
        .into_iter()
        .flatten()
        .any(|(_, v)| *v == value)
}

/// `\limits` round the operator before it, and a command of one argument round the item after it.
fn placed(items: Vec<TypstNode>) -> Vec<TypstNode> {
    let mut out: Vec<TypstNode> = Vec::with_capacity(items.len());
    let mut items = items.into_iter();
    while let Some(item) = items.next() {
        let word = match &item {
            TypstNode::Supsub { base, .. } => base,
            other => other,
        };
        if is_word(word, &["limits", "nolimits"]) {
            let name = if is_word(word, &["limits"]) {
                "limits"
            } else {
                "scripts"
            };
            let Some(before) = out.pop() else { continue };
            out.push(on_base(item, |_| TypstNode::func(name, vec![before])));
            continue;
        }
        let call = match &item {
            TypstNode::Terminal(t) if t.ty == Symbol => {
                CALLS.iter().find(|(n, _)| *n == t.value.as_ref())
            }
            _ => None,
        };
        match call {
            Some(call) => {
                if let Some(next) = items.next() {
                    out.push(on_base(next, |arg| called(call, arg)));
                }
            }
            None => out.push(item),
        }
    }
    out
}

/// A node with its base, or itself when it has no scripts, changed.
fn on_base(node: TypstNode, change: impl FnOnce(TypstNode) -> TypstNode) -> TypstNode {
    match node {
        TypstNode::Supsub { base, sup, sub } => TypstNode::Supsub {
            base: Box::new(change(*base)),
            sup,
            sub,
        },
        other => change(other),
    }
}

fn called((command, name): &(&'static str, &'static str), arg: TypstNode) -> TypstNode {
    let literal = |value| TypstToken::new(Literal, value).node();
    match *command {
        // no leading, so the frame goes round all of a tall formula
        "boxed" => TypstNode::Leftright {
            lr: false,
            body: Box::new(TypstNode::func("display", vec![arg])),
            left: Some(TypstToken::new(
                Literal,
                "#box(stroke: 0.4pt, inset: (x: 3pt), outset: (y: 3pt))[#set par(leading: 0pt); $",
            )),
            right: Some(TypstToken::new(Literal, "$]")),
        },
        "phantom" | "hphantom" => TypstNode::MarkupFunc {
            head: TypstToken::new(Symbol, name),
            fragments: vec![arg],
            options: Vec::new(),
        },
        "bcancel" | "xcancel" => TypstNode::FuncCall {
            head: TypstToken::new(Symbol, name),
            args: vec![arg],
            options: vec![(
                if *command == "bcancel" {
                    "inverted"
                } else {
                    "cross"
                },
                literal("#true"),
            )],
        },
        _ => TypstNode::func(name, vec![arg]),
    }
}

/// `a/b` as `frac(a, b)`, without the brackets its parts needed; anything else as it is.
fn fraction_call(node: TypstNode) -> TypstNode {
    let TypstNode::Fraction(args) = node else {
        return node;
    };
    let bare = |arg: TypstNode| match arg {
        // \pmod's brackets are its own
        TypstNode::Leftright {
            lr: false,
            body,
            left,
            right,
        } if left == Some(LEFT_PAREN)
            && right == Some(RIGHT_PAREN)
            && !matches!(&*body, TypstNode::Group(items) if items.first().is_some_and(|n| is_word(n, &["mod"]))) =>
        {
            *body
        }
        other => other,
    };
    TypstNode::func("frac", args.into_iter().map(bare).collect())
}

/// Whether a group is one pair of brackets round everything in it, which scripts already go on.
fn is_bracketed(items: &[TypstNode]) -> bool {
    let open = |n: &TypstNode| {
        is_element(n, &["(", "[", "{"]) || is_word(n, &["floor.l", "ceil.l", "chevron.l"])
    };
    let close = |n: &TypstNode| {
        is_element(n, &[")", "]", "}"]) || is_word(n, &["floor.r", "ceil.r", "chevron.r"])
    };
    let mut depth = 0usize;
    for (i, item) in items.iter().enumerate() {
        if open(item) {
            depth += 1;
        } else if close(item) {
            depth = depth.saturating_sub(1);
        }
        if depth == 0 {
            return i > 0 && i + 1 == items.len();
        }
    }
    false
}

/// What scripts go on, as one item, so they land on all of it and not on its last part.
fn whole_base(base: TypstNode) -> TypstNode {
    match base {
        TypstNode::Group(items) if items.is_empty() => NOTHING.node(),
        TypstNode::Terminal(token) if token == NONE => NOTHING.node(),
        TypstNode::Group(items) if !is_bracketed(&items) => one_atom(TypstNode::Group(items)),
        TypstNode::Supsub { .. } => one_atom(base),
        TypstNode::Fraction(_) => fraction_call(base),
        other => other,
    }
}

/// TeX's braces: the maths in them as one ordinary atom.
fn one_atom(node: TypstNode) -> TypstNode {
    TypstNode::func("class", vec![TypstToken::new(Text, "normal").node(), node])
}

/// A script in brackets, which Typst doesn't print, when it is more than one item (the port
/// leaves those of `\overset` and `\underset` out).
fn whole_script(script: TypstNode) -> TypstNode {
    match script {
        TypstNode::Group(_) | TypstNode::Supsub { .. } | TypstNode::Fraction(_) => {
            TypstNode::Leftright {
                lr: false,
                body: Box::new(script),
                left: Some(LEFT_PAREN),
                right: Some(RIGHT_PAREN),
            }
        }
        other => other,
    }
}

/// A matrix with the `\hline`s its rows start with as the lines `augment` draws.
fn ruled(
    head: TypstToken,
    matrix: Vec<Vec<TypstNode>>,
    mut options: Options,
    call: bool,
) -> TypstNode {
    let mut lines = Vec::new();
    let mut rows = Vec::with_capacity(matrix.len());
    let is_rule = |n: &TypstNode| is_word(n, &["hline"]);
    for mut row in matrix {
        let mut ruled = false;
        if let Some(cell) = row.first_mut() {
            if is_rule(cell) {
                *cell = TypstNode::Group(Vec::new());
                ruled = true;
            }
            if let TypstNode::Group(items) = cell {
                let count = items.iter().take_while(|n| is_rule(n)).count();
                items.drain(..count);
                ruled |= count > 0;
            }
        }
        if ruled {
            lines.push(rows.len().to_string());
        }
        // the row a last \hline makes after its \\ holds nothing else
        let empty = matches!(row.as_slice(), [TypstNode::Group(items)] if items.is_empty());
        if !(ruled && empty) {
            rows.push(row);
        }
    }
    if !lines.is_empty() && head == MAT {
        let across = format!("hline: ({},)", lines.join(", "));
        let down = options.iter().position(|(name, _)| *name == "augment");
        let down = down.map(|at| options.remove(at).1.head().value.to_string());
        let down = match down.as_deref().map(|d| d.trim_start_matches('#')) {
            Some(d) if d.starts_with('(') => {
                format!(", {}", d.trim_start_matches('(').trim_end_matches(')')) + ")"
            }
            Some(d) => format!(", vline: {d}"),
            None => String::new(),
        };
        let value = TypstToken::owned(Literal, format!("#({across}{down})"));
        options.push(("augment", value.node()));
    }
    let inside = call || head == MAT || head == CASES;
    debug_assert!(inside || head == NONE);
    TypstNode::MatrixLike {
        head,
        matrix: rows
            .into_iter()
            .map(|row| row.into_iter().map(|cell| tidy(cell, inside)).collect())
            .collect(),
        options,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(tex: &str) -> String {
        house_maths(tex, &mut Vec::new()).unwrap_or_default()
    }

    // convert-b-18 and -21: the value printed is the LaTeX's
    #[test]
    fn scripts_land_on_the_whole_base() {
        assert_eq!(t("\\frac{a}{b}^2"), "frac(a, b)^2");
        assert_eq!(t("\\frac{a+b}{c}_i"), "frac(a + b, c)_i");
        assert_eq!(t("{a+b}^2"), "class(\"normal\", a + b)^2");
        assert_eq!(t("{x^2}^3"), "class(\"normal\", x^2)^3");
        assert_eq!(t("{}^{14}C"), "\"\"^14 C");
        // brackets are one item already
        assert_eq!(t("\\left(a+b\\right)^2"), "(a + b)^2");
        assert_eq!(t("{(a+b)}^2"), "(a + b)^2");
        assert_eq!(t("{(a)+(b)}^2"), "class(\"normal\", (a) + (b))^2");
        assert_eq!(t("\\lfloor x \\rfloor^2"), t("\\lfloor x \\rfloor") + "^2");
        assert_eq!(t("x^2 + \\frac{a}{b}(x)"), "x^2 + a/b (x)");
        assert_eq!(t("\\overset{a+b}{=}"), "limits(=)^(a + b)");
        assert_eq!(t("{_a}"), "\"\"_a");
    }

    // convert-b-17
    #[test]
    fn limits_go_round_their_operator() {
        assert_eq!(
            t("\\prod\\limits_{i=1}^n a_i"),
            "limits(product)_(i = 1)^n a_i"
        );
        assert_eq!(t("\\sum\\nolimits_i x"), "scripts(sum)_i x");
        assert_eq!(t("\\int\\limits x"), "limits(integral) x");
        assert_eq!(t("\\limits"), "\"\"");
    }

    // convert-b-16 and -22
    #[test]
    fn commands_are_functions_symbols_or_words() {
        assert_eq!(t("a \\otimes b"), "a times.o b");
        assert_eq!(
            t("\\aleph_0 \\vDash \\varkappa"),
            "aleph_0 tack.rr kappa.alt"
        );
        assert_eq!(t("\\phantom{x}y"), "#hide()[$x$] y");
        assert_eq!(t("\\left( a \\middle| b \\right)"), "(a mid(|) b)");
        assert_eq!(t("\\check{x}^2"), "caron(x)^2");
        assert_eq!(t("\\text{say \"hi\"}"), "\"say \\\"hi\\\"\"");
        assert_eq!(
            t("a \\not\\perp b \\not\\in c"),
            "a cancel(perp) b in.not c"
        );
        assert_eq!(t("\\sqrt{a;b}"), "sqrt(a semi b)");
        let mut unknown = Vec::new();
        let out = house_maths("a \\wombat b + \\wombat", &mut unknown);
        assert_eq!(out.as_deref(), Some("a \"wombat\" b + \"wombat\""));
        assert_eq!(unknown, ["wombat"]);
    }

    #[test]
    fn an_arrays_rules_are_drawn() {
        assert_eq!(
            t("\\begin{array}{c|c} \\hline a & b \\\\ \\hline c & d \\\\ \\hline \\end{array}"),
            "mat(delim: #none, align: #center, augment: #(hline: (0, 1, 2,), vline: 1), a, b; c, d)"
        );
    }

    #[test]
    fn the_names_are_sorted_and_none_is_one_the_port_needs() {
        assert!(NAMES.is_sorted_by_key(|(name, _)| *name));
        assert!(CALLS.iter().all(|(name, _)| symbol(name).is_none()));
    }
}
