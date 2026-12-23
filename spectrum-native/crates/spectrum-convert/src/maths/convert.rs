//! tex2typst's TeX → Typst tree conversion (`convert_tex_node_to_typst` in `convert.ts`).

use super::symbol;
use super::tex::{TexNode, TexToken, TexTokenType};
use super::typst::{
    CASES, LEFT_PAREN, MAT, NONE, Options, RIGHT_PAREN, TypstNode, TypstToken, TypstTokenType,
};

use TypstTokenType::{Element, Literal, Symbol, Text};

/// Operators Typst writes upright by itself, so `\operatorname{mod}` is just `mod`.
const INTRINSIC_OPS: &[&str] = &["dim", "id", "im", "mod", "Pr", "sech", "csch"];

const VERTICAL_BAR: TypstToken = TypstToken::new(Element, "|");
const LEFT_ANGLE: TypstToken = TypstToken::new(Symbol, "chevron.l");
const RIGHT_ANGLE: TypstToken = TypstToken::new(Symbol, "chevron.r");
const LEFT_BRACE: TypstToken = TypstToken::new(Element, "{");
const RIGHT_BRACE: TypstToken = TypstToken::new(Element, "}");

fn sym(value: &'static str) -> TypstNode {
    TypstToken::new(Symbol, value).node()
}

fn text(value: &'static str) -> TypstNode {
    TypstToken::new(Text, value).node()
}

/// `_tex_token_str_to_typst`; the outer `None` is the JavaScript's `null` (an unknown command).
fn token_str_to_typst(token: &str) -> Option<String> {
    if token.len() == 1 && token.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(token.to_owned());
    }
    match token {
        "/" => Some("\\/".to_owned()),
        "\\\\" | "\\{" | "\\}" | "\\%" => Some(token.get(1..).unwrap_or_default().to_owned()),
        "\\$" | "\\#" | "\\&" | "\\_" => Some(token.to_owned()),
        _ => match token.strip_prefix('\\') {
            Some(name) => symbol(name).map(str::to_owned),
            None => Some(token.to_owned()),
        },
    }
}

/// `tex_token_to_typst` with `nonStrict`: an unknown command keeps its name.
fn token_to_typst(token: &TexToken) -> Option<TypstToken> {
    let ty = match token.ty {
        TexTokenType::Empty => return Some(NONE),
        TexTokenType::Command => Symbol,
        TexTokenType::Element => Element,
        TexTokenType::Literal => Literal,
        TexTokenType::Comment => TypstTokenType::Comment,
        TexTokenType::Space => TypstTokenType::Space,
        TexTokenType::Newline => TypstTokenType::Newline,
        TexTokenType::Control => {
            let typst = match token.value.as_str() {
                "\\\\" => return Some(TypstToken::new(TypstTokenType::Control, "\\")),
                "~" => symbol("~")?,
                other => symbol(other.get(1..).unwrap_or_default())?,
            };
            return Some(TypstToken::new(Symbol, typst));
        }
        TexTokenType::Unknown => return None,
    };
    let value = token_str_to_typst(&token.value)
        .unwrap_or_else(|| token.value.get(1..).unwrap_or_default().to_owned());
    Some(TypstToken::owned(ty, value))
}

/// `appendWithBracketsIfNeeded`.
fn bracketed(node: TypstNode) -> TypstNode {
    match node {
        TypstNode::Group(_)
        | TypstNode::Supsub { .. }
        | TypstNode::MatrixLike { .. }
        | TypstNode::Fraction(_) => TypstNode::Leftright {
            lr: false,
            body: Box::new(node),
            left: Some(LEFT_PAREN),
            right: Some(RIGHT_PAREN),
        },
        other => other,
    }
}

fn convert_all(nodes: &[TexNode]) -> Option<Vec<TypstNode>> {
    nodes.iter().map(convert).collect()
}

pub(super) fn convert(node: &TexNode) -> Option<TypstNode> {
    match node {
        TexNode::Terminal(head) => {
            if head.is(TexTokenType::Control, "\\!") {
                // \! -> #h(-math.thin.amount)
                return Some(TypstNode::func(
                    "#h",
                    vec![TypstToken::new(Literal, "-math.thin.amount").node()],
                ));
            }
            Some(token_to_typst(head)?.node())
        }
        TexNode::Text(head) => Some(TypstToken::owned(Text, head.value.clone()).node()),
        TexNode::Group(items) => Some(TypstNode::Group(convert_all(items)?)),
        TexNode::SupSub { base, sup, sub } => supsub(base, sup.as_deref(), sub.as_deref()),
        TexNode::LeftRight { body, left, right } => left_right(body, left.as_ref(), right.as_ref()),
        TexNode::FuncCall { head, args, data } => func_call(node, head, args, data.as_deref()),
        TexNode::BeginEnd { head, matrix, data } => begin_end(&head.value, matrix, data.as_deref()),
    }
}

fn supsub(base: &TexNode, sup: Option<&TexNode>, sub: Option<&TexNode>) -> Option<TypstNode> {
    if let TexNode::FuncCall { head, args, .. } = base {
        // \overbrace{X}^{Y} -> overbrace(X, Y), \underbrace{X}_{Y} -> underbrace(X, Y)
        let brace = match (head.value.as_str(), sup, sub) {
            ("\\overbrace", Some(label), _) => Some(("overbrace", label)),
            ("\\underbrace", _, Some(label)) => Some(("underbrace", label)),
            _ => None,
        };
        if let Some((name, label)) = brace {
            return Some(TypstNode::func(
                name,
                vec![convert(args.first()?)?, convert(label)?],
            ));
        }
    }
    Some(TypstNode::Supsub {
        base: Box::new(convert(base)?),
        sup: match sup {
            Some(sup) => Some(Box::new(bracketed(convert(sup)?))),
            None => None,
        },
        sub: match sub {
            Some(sub) => Some(Box::new(bracketed(convert(sub)?))),
            None => None,
        },
    })
}

fn left_right(
    body: &TexNode,
    left: Option<&TexToken>,
    right: Option<&TexToken>,
) -> Option<TypstNode> {
    let body = convert(body)?;
    if let (Some(left), Some(right)) = (left, right) {
        let typ_left = token_to_typst(left)?;
        let typ_right = token_to_typst(right)?;
        if left.value == "\\|" && right.value == "\\|" {
            return Some(TypstNode::func("norm", vec![body]));
        }
        // pairs Typst matches by itself, so no lr()
        let pair = format!("{}{}", left.value, right.value);
        if [
            "[]",
            "()",
            "\\{\\}",
            "\\lfloor\\rfloor",
            "\\lceil\\rceil",
            "\\lfloor\\rceil",
        ]
        .contains(&pair.as_str())
        {
            return Some(TypstNode::Group(vec![
                typ_left.node(),
                body,
                typ_right.node(),
            ]));
        }
    }
    let mut typ_left = match left {
        Some(t) => Some(token_to_typst(t)?),
        None => None,
    };
    let mut typ_right = match right {
        Some(t) => Some(token_to_typst(t)?),
        None => None,
    };
    if typ_left.as_ref().is_some_and(|t| t.value == "<") {
        typ_left = Some(LEFT_ANGLE);
    }
    if typ_right.as_ref().is_some_and(|t| t.value == ">") {
        typ_right = Some(RIGHT_ANGLE);
    }
    // with one side missing (\left. or \right.), the other side's bracket is escaped so lr() compiles
    let escape = |t: TypstToken| {
        if ["(", ")", "{", "["].contains(&t.value.as_ref()) {
            TypstToken::owned(Element, format!("\\{}", t.value))
        } else {
            t
        }
    };
    match (&typ_left, &typ_right) {
        (None, Some(_)) => typ_right = typ_right.map(escape),
        (Some(_), None) => typ_left = typ_left.map(escape),
        _ => {}
    }
    Some(TypstNode::Leftright {
        lr: true,
        body: Box::new(body),
        left: typ_left,
        right: typ_right,
    })
}

fn func_call(
    node: &TexNode,
    head: &TexToken,
    args: &[TexNode],
    data: Option<&TexNode>,
) -> Option<TypstNode> {
    let first = convert(args.first()?)?;
    let class =
        |name: &'static str, first: TypstNode| TypstNode::func("class", vec![text(name), first]);
    // every argument. The first isn't converted again: twice a level is 2ⁿ times, n levels down
    let all = |first: TypstNode| {
        let mut out = vec![first];
        out.extend(convert_all(args.get(1..)?)?);
        Some(out)
    };
    Some(match head.value.as_str() {
        // \sqrt[3]{x} -> root(3, x)
        "\\sqrt" if data.is_some() => TypstNode::func("root", vec![convert(data?)?, first]),
        "\\mathbf" => TypstNode::func("upright", vec![TypstNode::func("bold", vec![first])]),
        "\\overrightarrow" => TypstNode::func("arrow", vec![first]),
        "\\overleftarrow" => TypstNode::func("accent", vec![first, sym("arrow.l")]),
        "\\operatorname" | "\\operatorname*" => {
            let name = first.head().value.to_string();
            if INTRINSIC_OPS.contains(&name.as_str()) {
                return Some(TypstToken::owned(Symbol, name).node());
            }
            let mut options = Vec::new();
            if head.value == "\\operatorname*" {
                options.push(("limits", TypstToken::new(Literal, "#true").node()));
            }
            TypstNode::FuncCall {
                head: TypstToken::new(Symbol, "op"),
                args: vec![TypstToken::owned(Text, name).node()],
                options,
            }
        }
        // \textcolor{red}{2y} -> #text(fill: red)[$2y$]
        "\\textcolor" => TypstNode::MarkupFunc {
            head: TypstToken::new(Symbol, "#text"),
            fragments: vec![convert(args.get(1)?)?],
            options: vec![("fill", first)],
        },
        "\\substack" | "\\displaylines" | "\\mathinner" => first,
        "\\mathrel" => class("relation", first),
        "\\mathbin" => class("binary", first),
        "\\mathop" => class("large", first),
        // \not X -> X.not
        "\\not" => match first {
            TypstNode::Terminal(t) if t.ty == Symbol => {
                TypstToken::owned(Symbol, format!("{}.not", t.value)).node()
            }
            TypstNode::Terminal(t) if t.value == "=" => sym("eq.not"),
            _ => return None,
        },
        // \pmod y -> (mod y)
        "\\pmod" => TypstNode::Leftright {
            lr: false,
            body: Box::new(TypstNode::Group(vec![sym("mod"), first])),
            left: Some(LEFT_PAREN),
            right: Some(RIGHT_PAREN),
        },
        "\\overset" => overset(node, args)?,
        // \underset{X}{Y} -> limits(Y)_X
        "\\underset" => TypstNode::Supsub {
            base: Box::new(TypstNode::func("limits", vec![convert(args.get(1)?)?])),
            sup: None,
            sub: Some(Box::new(first)),
        },
        "\\bra" | "\\ket" | "\\braket" | "\\set" | "\\Bra" | "\\Ket" | "\\Braket" | "\\Set" => {
            braket(&head.value, first)
        }
        // \frac{a}{b} -> a / b
        "\\frac" => TypstNode::Fraction(all(first)?.into_iter().map(bracketed).collect()),
        // \mathbb{R} -> RR
        "\\mathbb" if is_mathbb_capital(&node.to_tex_string()) => {
            TypstToken::owned(Symbol, first.head().value.repeat(2)).node()
        }
        // \mathrm{d} -> dif
        "\\mathrm" if node.to_tex_string() == "\\mathrm{d}" => sym("dif"),
        _ => TypstNode::FuncCall {
            head: token_to_typst(head)?,
            args: all(first)?,
            options: Vec::new(),
        },
    })
}

/// `/^\\mathbb{[A-Z]}$/`
fn is_mathbb_capital(tex: &str) -> bool {
    tex.strip_prefix("\\mathbb{")
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|inner| inner.len() == 1 && inner.chars().all(|c| c.is_ascii_uppercase()))
}

/// \overset{X}{Y} -> limits(Y)^X, and \overset{\text{def}}{=} -> eq.def.
fn overset(node: &TexNode, args: &[TexNode]) -> Option<TypstNode> {
    let [sup, base] = args else { return None };
    if ["\\overset{\\text{def}}{=}", "\\overset{d e f}{=}"].contains(&node.to_tex_string().as_str())
    {
        return Some(sym("eq.def"));
    }
    Some(TypstNode::Supsub {
        base: Box::new(TypstNode::func("limits", vec![convert(base)?])),
        sup: Some(Box::new(convert(sup)?)),
        sub: None,
    })
}

/// The braket package. The capitalised ones are `lr()` and turn the `|` inside into `mid(|)` (`\Set` only the first).
fn braket(command: &str, first: TypstNode) -> TypstNode {
    let (lr, left, right) = match command {
        "\\bra" => (false, LEFT_ANGLE, VERTICAL_BAR),
        "\\ket" => (false, VERTICAL_BAR, RIGHT_ANGLE),
        "\\braket" => (false, LEFT_ANGLE, RIGHT_ANGLE),
        "\\set" => (false, LEFT_BRACE, RIGHT_BRACE),
        "\\Bra" => (true, LEFT_ANGLE, VERTICAL_BAR),
        "\\Ket" => (true, VERTICAL_BAR, RIGHT_ANGLE),
        "\\Braket" => (true, LEFT_ANGLE, RIGHT_ANGLE),
        _ => (true, LEFT_BRACE, RIGHT_BRACE),
    };
    let body = match command {
        "\\Braket" => mid_bars(first, false),
        "\\Set" => mid_bars(first, true),
        _ => first,
    };
    TypstNode::Leftright {
        lr,
        body: Box::new(body),
        left: Some(left),
        right: Some(right),
    }
}

/// `process_vertical_bar`.
fn mid_bars(node: TypstNode, once: bool) -> TypstNode {
    let mid = || TypstNode::func("mid", vec![VERTICAL_BAR.node()]);
    let is_bar = |n: &TypstNode| matches!(n, TypstNode::Terminal(t) if *t == VERTICAL_BAR);
    match node {
        n if is_bar(&n) => mid(),
        TypstNode::Group(mut items) => {
            for item in &mut items {
                if is_bar(item) {
                    *item = mid();
                    if once {
                        break;
                    }
                }
            }
            TypstNode::Group(items)
        }
        other => other,
    }
}

fn begin_end(env: &str, matrix: &[Vec<TexNode>], data: Option<&TexNode>) -> Option<TypstNode> {
    let mut matrix = matrix
        .iter()
        .map(|row| convert_all(row))
        .collect::<Option<Vec<_>>>()?;
    let matrix_like = |head: TypstToken, matrix, options| {
        Some(TypstNode::MatrixLike {
            head,
            matrix,
            options,
        })
    };
    if env.starts_with("align") {
        // align, align*, alignat, aligned, ...
        return matrix_like(NONE, matrix, Vec::new());
    }
    match env {
        "cases" => return matrix_like(CASES, matrix, Vec::new()),
        "subarray" => {
            match data.map(|d| d.head().value.as_str()) {
                Some("r") => matrix
                    .iter_mut()
                    .for_each(|row| row.push(TypstToken::new(Element, "").node())),
                Some("l") => matrix
                    .iter_mut()
                    .for_each(|row| row.insert(0, TypstToken::new(Element, "").node())),
                _ => {}
            }
            return matrix_like(NONE, matrix, Vec::new());
        }
        "array" => {
            let mut options = vec![("delim", NONE.node())];
            options.extend(array_align_options(&data?.head().value));
            return matrix_like(MAT, matrix, options);
        }
        _ => {}
    }
    let delim = match env {
        "matrix" => NONE,
        // mat's default delimiter is "("
        "pmatrix" => return matrix_like(MAT, matrix, Vec::new()),
        "bmatrix" => TypstToken::new(Text, "["),
        "Bmatrix" => TypstToken::new(Text, "{"),
        "vmatrix" => TypstToken::new(Text, "|"),
        "Vmatrix" => TypstToken::new(Symbol, "bar.v.double"),
        _ => return None,
    };
    matrix_like(MAT, matrix, vec![("delim", delim.node())])
}

/// `convert_tex_array_align_literal`: `{c|c}` -> `augment: #1, align: #center`.
fn array_align_options(literal: &str) -> Options {
    let mut options = Vec::new();
    let mut vlines = Vec::new();
    let mut column = 0;
    for c in literal.chars() {
        match c {
            '|' => vlines.push(column.to_string()),
            'l' | 'c' | 'r' => column += 1,
            _ => {}
        }
    }
    if !vlines.is_empty() {
        let augment = match vlines.as_slice() {
            [one] => format!("#{one}"),
            many => format!("#(vline: ({}))", many.join(", ")),
        };
        options.push(("augment", TypstToken::owned(Literal, augment).node()));
    }
    let alignments: Vec<&'static str> = literal
        .chars()
        .filter_map(|c| match c {
            'l' => Some("#left"),
            'c' => Some("#center"),
            'r' => Some("#right"),
            _ => None,
        })
        .collect();
    if let Some(first) = alignments.first() {
        let align = if alignments.iter().all(|a| a == first) {
            *first
        } else {
            "#center"
        };
        options.push(("align", TypstToken::new(Literal, align).node()));
    }
    options
}
