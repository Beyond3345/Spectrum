//! tex2typst's Typst tokens and syntax tree (`typst-types.ts`), and how each node serialises into tokens.

use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TypstTokenType {
    None,
    Symbol,
    Element,
    Literal,
    Text,
    Comment,
    Space,
    Control,
    Newline,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct TypstToken {
    pub(super) ty: TypstTokenType,
    pub(super) value: Cow<'static, str>,
}

impl TypstToken {
    pub(super) const fn new(ty: TypstTokenType, value: &'static str) -> Self {
        Self {
            ty,
            value: Cow::Borrowed(value),
        }
    }

    pub(super) fn owned(ty: TypstTokenType, value: String) -> Self {
        Self {
            ty,
            value: Cow::Owned(value),
        }
    }

    pub(super) fn node(self) -> TypstNode {
        TypstNode::Terminal(self)
    }

    pub(super) fn to_js_string(&self) -> String {
        match self.ty {
            TypstTokenType::Text => format!("\"{}\"", self.value),
            TypstTokenType::Comment => format!("//{}", self.value),
            _ => self.value.to_string(),
        }
    }
}

pub(super) const NONE: TypstToken = TypstToken::new(TypstTokenType::None, "#none");
pub(super) const SOFT_SPACE: TypstToken = TypstToken::new(TypstTokenType::Control, " ");
pub(super) const LEFT_PAREN: TypstToken = TypstToken::new(TypstTokenType::Element, "(");
pub(super) const RIGHT_PAREN: TypstToken = TypstToken::new(TypstTokenType::Element, ")");
pub(super) const MAT: TypstToken = TypstToken::new(TypstTokenType::Symbol, "mat");
pub(super) const CASES: TypstToken = TypstToken::new(TypstTokenType::Symbol, "cases");
const LR: TypstToken = TypstToken::new(TypstTokenType::Symbol, "lr");

/// Named arguments in the order the JavaScript object got them.
pub(super) type Options = Vec<(&'static str, TypstNode)>;

#[derive(Clone, Debug)]
pub(super) enum TypstNode {
    Terminal(TypstToken),
    Group(Vec<TypstNode>),
    Supsub {
        base: Box<TypstNode>,
        sup: Option<Box<TypstNode>>,
        sub: Option<Box<TypstNode>>,
    },
    FuncCall {
        head: TypstToken,
        args: Vec<TypstNode>,
        options: Options,
    },
    Fraction(Vec<TypstNode>),
    /// `lr` is whether it's written `lr(...)`.
    Leftright {
        lr: bool,
        body: Box<TypstNode>,
        left: Option<TypstToken>,
        right: Option<TypstToken>,
    },
    /// `head` is `mat`, `cases` or `NONE` (an aligned block).
    MatrixLike {
        head: TypstToken,
        matrix: Vec<Vec<TypstNode>>,
        options: Options,
    },
    /// `#text(fill: red)[$...$]`.
    MarkupFunc {
        head: TypstToken,
        fragments: Vec<TypstNode>,
        options: Options,
    },
}

/// How deep inside function-call parentheses serialisation is (`env.insideFunctionDepth`).
pub(super) struct Env {
    pub(super) depth: usize,
}

impl TypstNode {
    pub(super) fn func(head: &'static str, args: Vec<TypstNode>) -> Self {
        Self::FuncCall {
            head: TypstToken::new(TypstTokenType::Symbol, head),
            args,
            options: Vec::new(),
        }
    }

    pub(super) fn head(&self) -> Cow<'_, TypstToken> {
        match self {
            Self::Terminal(head)
            | Self::FuncCall { head, .. }
            | Self::MatrixLike { head, .. }
            | Self::MarkupFunc { head, .. } => Cow::Borrowed(head),
            Self::Leftright { lr: true, .. } => Cow::Owned(LR),
            Self::Group(_) | Self::Supsub { .. } | Self::Fraction(_) | Self::Leftright { .. } => {
                Cow::Owned(NONE)
            }
        }
    }

    /// `TypstNode.toString()`: only a terminal has one; the base class throws.
    fn to_js_string(&self) -> Option<String> {
        match self {
            Self::Terminal(token) => Some(token.to_js_string()),
            _ => None,
        }
    }

    fn is_left_spaceful(&self) -> bool {
        match self {
            Self::Terminal(t) => match t.ty {
                TypstTokenType::Space | TypstTokenType::Newline => false,
                TypstTokenType::Symbol | TypstTokenType::Element => {
                    !["(", "!", ",", ")", "}", "]"].contains(&t.value.as_ref())
                }
                _ => true,
            },
            Self::Group(items) => items.first().is_some_and(Self::is_left_spaceful),
            _ => true,
        }
    }

    fn is_right_spaceful(&self) -> bool {
        match self {
            Self::Terminal(t) => match t.ty {
                TypstTokenType::Text => true,
                TypstTokenType::Symbol | TypstTokenType::Element => {
                    ["+", "=", ",", "\\/", "dot", "dot.op", "arrow", "arrow.r"]
                        .contains(&t.value.as_ref())
                }
                _ => false,
            },
            Self::Group(items) => items.last().is_some_and(Self::is_right_spaceful),
            Self::FuncCall { head, .. } => !["op", "bold", "dot"].contains(&head.value.as_ref()),
            Self::MatrixLike { .. } => false,
            _ => true,
        }
    }

    /// `serialize`; `None` where the JavaScript throws.
    pub(super) fn serialize(&self, env: &mut Env) -> Option<Vec<TypstToken>> {
        let mut q = Vec::new();
        match self {
            Self::Terminal(head) => return serialize_terminal(head, env),
            Self::Group(items) => return serialize_group(items, env),
            Self::Supsub { base, sup, sub } => {
                q.extend(base.serialize(env)?);
                let has_prime = sup.as_ref().is_some_and(|s| {
                    s.head().ty == TypstTokenType::Element && s.head().value == "'"
                });
                if has_prime {
                    // y_1' is written y'_1: Typst doesn't place a prime after a subscript well
                    q.push(TypstToken::new(TypstTokenType::Element, "'"));
                }
                if let Some(sub) = sub {
                    q.push(TypstToken::new(TypstTokenType::Element, "_"));
                    q.extend(sub.serialize(env)?);
                }
                if let Some(sup) = sup.as_ref().filter(|_| !has_prime) {
                    q.push(TypstToken::new(TypstTokenType::Element, "^"));
                    q.extend(sup.serialize(env)?);
                }
            }
            Self::FuncCall {
                head,
                args,
                options,
            } => {
                q.push(head.clone());
                env.depth += 1;
                q.push(LEFT_PAREN);
                for (i, arg) in args.iter().enumerate() {
                    q.extend(arg.serialize(env)?);
                    if i + 1 < args.len() {
                        q.push(TypstToken::new(TypstTokenType::Element, ","));
                        q.push(SOFT_SPACE);
                    }
                }
                for (key, value) in options {
                    q.push(TypstToken::owned(
                        TypstTokenType::Literal,
                        format!(", {key}: {}", value.to_js_string()?),
                    ));
                }
                q.push(RIGHT_PAREN);
                env.depth -= 1;
            }
            Self::Fraction(args) => {
                let [numerator, denominator] = args.as_slice() else {
                    return None;
                };
                q.extend(numerator.serialize(env)?);
                q.push(TypstToken::new(TypstTokenType::Element, "/"));
                q.extend(denominator.serialize(env)?);
            }
            Self::Leftright {
                lr,
                body,
                left,
                right,
            } => {
                let starts_alpha = |t: &TypstToken| {
                    t.value
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_alphabetic())
                };
                if *lr {
                    q.extend([LR, LEFT_PAREN]);
                }
                if let Some(left) = left {
                    q.push(left.clone());
                    if starts_alpha(left) {
                        q.push(SOFT_SPACE);
                    }
                }
                q.extend(body.serialize(env)?);
                if let Some(right) = right {
                    if starts_alpha(right) {
                        q.push(SOFT_SPACE);
                    }
                    q.push(right.clone());
                }
                if *lr {
                    q.push(RIGHT_PAREN);
                }
            }
            Self::MatrixLike {
                head,
                matrix,
                options,
            } => return serialize_matrix(head, matrix, options, env),
            Self::MarkupFunc {
                head,
                fragments,
                options,
            } => {
                q.push(head.clone());
                // upstream never takes this back off, so every later comma is written `comma`
                env.depth += 1;
                q.push(LEFT_PAREN);
                for (i, (key, value)) in options.iter().enumerate() {
                    q.push(TypstToken::owned(
                        TypstTokenType::Literal,
                        format!("{key}: {}", value.to_js_string()?),
                    ));
                    if i + 1 < options.len() {
                        q.push(TypstToken::new(TypstTokenType::Element, ","));
                    }
                }
                q.push(RIGHT_PAREN);
                q.push(TypstToken::new(TypstTokenType::Literal, "["));
                for fragment in fragments {
                    q.push(TypstToken::new(TypstTokenType::Literal, "$"));
                    q.extend(fragment.serialize(env)?);
                    q.push(TypstToken::new(TypstTokenType::Literal, "$"));
                }
                q.push(TypstToken::new(TypstTokenType::Literal, "]"));
            }
        }
        Some(q)
    }
}

fn serialize_terminal(head: &TypstToken, env: &Env) -> Option<Vec<TypstToken>> {
    match head.ty {
        TypstTokenType::Element if head.value == "," && env.depth > 0 => Some(vec![
            SOFT_SPACE,
            TypstToken::new(TypstTokenType::Symbol, "comma"),
        ]),
        TypstTokenType::Symbol => {
            let name = shorthand(&head.value).map_or_else(|| head.value.clone(), Cow::Borrowed);
            Some(vec![TypstToken {
                ty: TypstTokenType::Symbol,
                value: name,
            }])
        }
        TypstTokenType::Space | TypstTokenType::Newline => head
            .value
            .chars()
            .filter(|c| *c != ' ')
            .map(|c| (c == '\n').then_some(TypstToken::new(TypstTokenType::Symbol, "\n")))
            .collect(),
        _ => Some(vec![head.clone()]),
    }
}

fn is_soft_space(token: Option<&TypstToken>) -> bool {
    token.is_some_and(|t| *t == SOFT_SPACE)
}

/// A group's items with soft spaces between them (`TypstTokenQueue`).
fn serialize_group(items: &[TypstNode], env: &mut Env) -> Option<Vec<TypstToken>> {
    let mut q: Vec<TypstToken> = Vec::new();
    let push_soft_space = |q: &mut Vec<TypstToken>| {
        if let Some(last) = q.last()
            && *last != SOFT_SPACE
            && !["(", "{", "["].contains(&last.value.as_ref())
        {
            q.push(SOFT_SPACE);
        }
    };
    for item in items {
        let mut tokens = item.serialize(env)?;
        if item.is_left_spaceful() {
            push_soft_space(&mut q);
        }
        if let Some(first) = tokens.first() {
            if *first == SOFT_SPACE && q.is_empty() {
                tokens.remove(0);
            } else if [")", "}", "]"].contains(&first.value.as_ref()) {
                while is_soft_space(q.last()) {
                    q.pop();
                }
            }
            q.extend(tokens);
        }
        if item.is_right_spaceful() {
            push_soft_space(&mut q);
        }
    }
    while is_soft_space(q.last()) {
        q.pop();
    }
    // "- a" -> "-a", "+ a" -> "+a"
    if q.first()
        .is_some_and(|t| t.ty == TypstTokenType::Element && (t.value == "-" || t.value == "+"))
    {
        while q.len() > 1 && is_soft_space(q.get(1)) {
            q.remove(1);
        }
    }
    Some(q)
}

fn serialize_matrix(
    head: &TypstToken,
    matrix: &[Vec<TypstNode>],
    options: &Options,
    env: &mut Env,
) -> Option<Vec<TypstToken>> {
    let el = |v: &'static str| TypstToken::new(TypstTokenType::Element, v);
    let (cell_sep, row_sep) = if *head == MAT {
        (el(","), el(";"))
    } else if *head == CASES {
        (el("&"), el(","))
    } else {
        (el("&"), TypstToken::new(TypstTokenType::Symbol, "\\"))
    };
    let mut q = Vec::new();
    let call = *head != NONE;
    if call {
        q.push(head.clone());
        env.depth += 1;
        q.push(LEFT_PAREN);
        for (key, value) in options {
            q.push(TypstToken::owned(
                TypstTokenType::Literal,
                format!("{key}: {}, ", value.to_js_string()?),
            ));
        }
    }
    for (i, row) in matrix.iter().enumerate() {
        for (j, cell) in row.iter().enumerate() {
            q.extend(cell.serialize(env)?);
            if j + 1 < row.len() {
                if cell_sep.value == "&" {
                    q.push(SOFT_SPACE);
                }
                q.extend([cell_sep.clone(), SOFT_SPACE]);
            } else if i + 1 < matrix.len() {
                if row_sep.value == "\\" {
                    q.push(SOFT_SPACE);
                }
                q.extend([row_sep.clone(), SOFT_SPACE]);
            }
        }
    }
    if call {
        q.push(RIGHT_PAREN);
        env.depth -= 1;
    }
    Some(q)
}

/// tex2typst's `shorthandMap` (`preferShorthands`).
fn shorthand(symbol: &str) -> Option<&'static str> {
    const MAP: &[(&str, &str)] = &[
        ("arrow.l.r.double.long", "<==>"),
        ("arrow.l.r.long", "<-->"),
        ("arrow.r.bar", "|->"),
        ("arrow.r.double.bar", "|=>"),
        ("arrow.r.double.long", "==>"),
        ("arrow.r.long", "-->"),
        ("arrow.r.long.squiggly", "~~>"),
        ("arrow.r.tail", ">->"),
        ("arrow.r.twohead", "->>"),
        ("arrow.l.double.long", "<=="),
        ("arrow.l.long", "<--"),
        ("arrow.l.long.squiggly", "<~~"),
        ("arrow.l.tail", "<-<"),
        ("arrow.l.twohead", "<<-"),
        ("arrow.l.r.double", "<=>"),
        ("colon.double.eq", "::="),
        ("dots.h", "..."),
        ("gt.triple", ">>>"),
        ("lt.triple", "<<<"),
        ("arrow.l.r", "<->"),
        ("arrow.r", "->"),
        ("arrow.r.double", "=>"),
        ("arrow.r.squiggly", "~>"),
        ("arrow.l", "<-"),
        ("arrow.l.squiggly", "<~"),
        ("bar.v.double", "||"),
        ("bracket.l.stroked", "[|"),
        ("bracket.r.stroked", "|]"),
        ("colon.eq", ":="),
        ("eq.colon", "=:"),
        ("eq.not", "!="),
        ("gt.double", ">>"),
        ("gt.eq", ">="),
        ("lt.double", "<<"),
        ("lt.eq", "<="),
        ("ast.op", "*"),
        ("minus", "-"),
        ("tilde.op", "~"),
    ];
    MAP.iter().find(|(k, _)| *k == symbol).map(|(_, v)| *v)
}
