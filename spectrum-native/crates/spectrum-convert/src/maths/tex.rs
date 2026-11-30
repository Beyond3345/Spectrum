//! tex2typst's TeX tokens and syntax tree (`tex-types.ts`), with the `toString` the converter compares against.

use super::is_js_space;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TexTokenType {
    Empty,
    Element,
    Command,
    Literal,
    Comment,
    Space,
    Newline,
    Control,
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct TexToken {
    pub(super) ty: TexTokenType,
    pub(super) value: String,
}

pub(super) static EMPTY: TexToken = TexToken {
    ty: TexTokenType::Empty,
    value: String::new(),
};

impl TexToken {
    pub(super) fn new(ty: TexTokenType, value: impl Into<String>) -> Self {
        Self {
            ty,
            value: value.into(),
        }
    }

    pub(super) fn is(&self, ty: TexTokenType, value: &str) -> bool {
        self.ty == ty && self.value == value
    }

    fn to_js_string(&self) -> String {
        if self.ty == TexTokenType::Comment {
            format!("%{}", self.value)
        } else {
            self.value.clone()
        }
    }
}

#[derive(Clone, Debug)]
pub(super) enum TexNode {
    Terminal(TexToken),
    /// `\text{...}`; the token is the literal.
    Text(TexToken),
    Group(Vec<TexNode>),
    SupSub {
        base: Box<TexNode>,
        sup: Option<Box<TexNode>>,
        sub: Option<Box<TexNode>>,
    },
    /// `data` is the `[n]` of `\sqrt[n]{x}`.
    FuncCall {
        head: TexToken,
        args: Vec<TexNode>,
        data: Option<Box<TexNode>>,
    },
    /// `None` delimiters are `\left.` / `\right.`.
    LeftRight {
        body: Box<TexNode>,
        left: Option<TexToken>,
        right: Option<TexToken>,
    },
    /// `head` is the environment name; `data` is the `{cc}` of `array` and `subarray`.
    BeginEnd {
        head: TexToken,
        matrix: Vec<Vec<TexNode>>,
        data: Option<Box<TexNode>>,
    },
}

impl TexNode {
    pub(super) fn head(&self) -> &TexToken {
        match self {
            Self::Terminal(head)
            | Self::Text(head)
            | Self::FuncCall { head, .. }
            | Self::BeginEnd { head, .. } => head,
            Self::Group(_) | Self::SupSub { .. } | Self::LeftRight { .. } => &EMPTY,
        }
    }

    /// The JavaScript's shallow `node.eq(token.toNode())`.
    pub(super) fn is_terminal(&self, ty: TexTokenType, value: &str) -> bool {
        matches!(self, Self::Terminal(head) if head.is(ty, value))
    }

    /// `TexNode.toString()`.
    pub(super) fn to_tex_string(&self) -> String {
        let mut tokens = Vec::new();
        self.serialize(&mut tokens);
        let mut buffer = String::new();
        for token in &tokens {
            write_token(&mut buffer, token);
        }
        buffer
    }

    fn serialize(&self, out: &mut Vec<TexToken>) {
        let el = |v: &str| TexToken::new(TexTokenType::Element, v);
        match self {
            Self::Terminal(head) => match head.ty {
                TexTokenType::Empty => {}
                TexTokenType::Space | TexTokenType::Newline => {
                    for c in head.value.chars() {
                        let ty = if c == ' ' {
                            TexTokenType::Space
                        } else {
                            TexTokenType::Newline
                        };
                        out.push(TexToken::new(ty, c));
                    }
                }
                _ => out.push(head.clone()),
            },
            Self::Text(head) => {
                out.extend([
                    TexToken::new(TexTokenType::Command, "\\text"),
                    el("{"),
                    head.clone(),
                    el("}"),
                ]);
            }
            Self::Group(items) => items.iter().for_each(|n| n.serialize(out)),
            Self::SupSub { base, sup, sub } => {
                base.serialize(out);
                for (mark, script) in [("_", sub), ("^", sup)] {
                    if let Some(script) = script {
                        out.push(TexToken::new(TexTokenType::Control, mark));
                        if wraps_in_braces(script) {
                            out.push(el("{"));
                            script.serialize(out);
                            out.push(el("}"));
                        } else {
                            script.serialize(out);
                        }
                    }
                }
            }
            Self::FuncCall { head, args, data } => {
                out.push(head.clone());
                if let (Some(data), "\\sqrt") = (data, head.value.as_str()) {
                    out.push(el("["));
                    data.serialize(out);
                    out.push(el("]"));
                }
                for arg in args {
                    out.push(el("{"));
                    arg.serialize(out);
                    out.push(el("}"));
                }
            }
            Self::LeftRight { body, left, right } => {
                out.push(TexToken::new(TexTokenType::Command, "\\left"));
                out.push(el(left.as_ref().map_or(".", |t| t.value.as_str())));
                body.serialize(out);
                out.push(TexToken::new(TexTokenType::Command, "\\right"));
                out.push(el(right.as_ref().map_or(".", |t| t.value.as_str())));
            }
            Self::BeginEnd { head, matrix, .. } => {
                out.extend([
                    TexToken::new(TexTokenType::Command, "\\begin"),
                    el("{"),
                    head.clone(),
                    el("}"),
                ]);
                out.push(TexToken::new(TexTokenType::Newline, "\n"));
                for (i, row) in matrix.iter().enumerate() {
                    for (j, cell) in row.iter().enumerate() {
                        cell.serialize(out);
                        if j + 1 != row.len() {
                            out.push(TexToken::new(TexTokenType::Control, "&"));
                        }
                    }
                    if i + 1 != matrix.len() {
                        out.push(TexToken::new(TexTokenType::Control, "\\\\"));
                    }
                }
                out.push(TexToken::new(TexTokenType::Newline, "\n"));
                out.extend([
                    TexToken::new(TexTokenType::Command, "\\end"),
                    el("{"),
                    head.clone(),
                    el("}"),
                ]);
            }
        }
    }
}

fn wraps_in_braces(node: &TexNode) -> bool {
    let head = node.head();
    matches!(node, TexNode::Group(_) | TexNode::SupSub { .. })
        || head.ty == TexTokenType::Empty
        || (head.ty == TexTokenType::Element
            && head.value.contains(|c: char| c.is_ascii_digit())
            && head.value.encode_utf16().count() > 1)
}

/// `writeTexTokenBuffer`.
fn write_token(buffer: &mut String, token: &TexToken) {
    let s = token.to_js_string();
    let last = buffer.chars().next_back();
    let single = |set: &str| {
        let mut chars = s.chars();
        matches!((chars.next(), chars.next()), (Some(c), None) if set.contains(c))
    };
    let no_space = token.ty == TexTokenType::Space
        || matches!(last, Some('{' | '(' | '[' | '|'))
        || (s == "[" && ends_with_command(buffer))
        || single(".,;:!?()]{}_^")
        || s == "\\{"
        || s == "\\}"
        || s == "'"
        || buffer.ends_with('_')
        || buffer.ends_with('^')
        || last.is_some_and(is_js_space)
        || s.chars().next().is_some_and(is_js_space)
        || buffer.is_empty()
        || ends_with_leading_sign(buffer)
        || buffer == "-"
        || buffer == "+"
        || (buffer.ends_with('&') && s == "=")
        || (last.is_some_and(|c| c.is_ascii_digit())
            && single("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"));
    if !no_space {
        buffer.push(' ');
    }
    buffer.push_str(&s);
}

/// `/\\\w+$/`
fn ends_with_command(buffer: &str) -> bool {
    let word = buffer.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    word.len() < buffer.len() && word.ends_with('\\')
}

/// `/[\(\[{]\s*(-|\+)$/`
fn ends_with_leading_sign(buffer: &str) -> bool {
    buffer.strip_suffix(['-', '+']).is_some_and(|rest| {
        rest.trim_end_matches(is_js_space)
            .ends_with(['(', '[', '{'])
    })
}
