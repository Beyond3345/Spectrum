//! tex2typst's TeX parser (`tex-parser.ts`).
//!
//! Every `None` is a place the JavaScript throws, including where it reads past the end of the token list.

use super::tex::{EMPTY, TexNode, TexToken, TexTokenType};
use super::tokenizer::{BINARY_COMMANDS, UNARY_COMMANDS, tokenize};

use TexTokenType::{Command, Control, Element, Literal, Newline, Space};

const IGNORED_COMMANDS: &[&str] = &[
    "bigl", "bigr", "bigm", "biggl", "biggr", "biggm", "Bigl", "Bigr", "Bigm", "Biggl", "Biggr",
    "Biggm",
];

const DELIMITER_ELEMENTS: &[&str] = &["(", ")", "[", "]", "|", "\\{", "\\}", ".", "\\|", "<", ">"];
const DELIMITER_COMMANDS: &[&str] = &[
    "lfloor", "rfloor", "lceil", "rceil", "langle", "rangle", "lparen", "rparen", "lbrace",
    "rbrace",
];

type Parsed = Option<(TexNode, usize)>;

pub(super) fn parse_tex(tex: &str) -> Option<TexNode> {
    let tokens = drop_spaces_around_scripts(tokenize(tex));
    let mut parser = Parser {
        tokens: &tokens,
        alignment_depth: 0,
        depth: 0,
    };
    parser.closure(0, None).map(|(node, _)| node)
}

fn is_script_mark(token: &TexToken) -> bool {
    token.is(Control, "_") || token.is(Control, "^")
}

/// `passIgnoreWhitespaceBeforeScriptMark`: spaces before or after `_` and `^` go.
fn drop_spaces_around_scripts(tokens: Vec<TexToken>) -> Vec<TexToken> {
    let keep: Vec<bool> = (0..tokens.len())
        .map(|i| {
            let space = tokens.get(i).is_some_and(|t| t.ty == Space);
            let next = tokens.get(i + 1).is_some_and(is_script_mark);
            let prev = i
                .checked_sub(1)
                .and_then(|p| tokens.get(p))
                .is_some_and(is_script_mark);
            !(space && (next || prev))
        })
        .collect();
    tokens
        .into_iter()
        .zip(keep)
        .filter_map(|(t, k)| k.then_some(t))
        .collect()
}

/// `process_styled_parts`: what follows `\displaystyle` or `\textstyle` becomes its argument.
fn process_styled_parts(nodes: Vec<TexNode>) -> Vec<TexNode> {
    let mut style: Option<TexToken> = None;
    let mut bucket: Vec<TexNode> = Vec::new();
    let mut res = Vec::new();
    let mut flush = |style: &Option<TexToken>, bucket: &mut Vec<TexNode>| {
        if !bucket.is_empty() {
            let g = if bucket.len() == 1 {
                bucket.remove(0)
            } else {
                TexNode::Group(std::mem::take(bucket))
            };
            res.push(match style {
                Some(head) => TexNode::FuncCall {
                    head: head.clone(),
                    args: vec![g],
                    data: None,
                },
                None => g,
            });
        }
    };
    for node in nodes {
        let head = node.head();
        if head.is(Command, "\\displaystyle") || head.is(Command, "\\textstyle") {
            flush(&style, &mut bucket);
            bucket.clear();
            style = Some(head.clone());
        } else {
            bucket.push(node);
        }
    }
    flush(&style, &mut bucket);
    res
}

fn is_space(node: &TexNode) -> bool {
    matches!(node.head().ty, Space | Newline)
}

struct Parser<'a> {
    tokens: &'a [TexToken],
    /// How many `\begin ... \end` levels deep the parser is.
    alignment_depth: i32,
    /// How many expressions the parser is inside.
    depth: usize,
}

/// No formula nests deeper than this. One that does isn't parsed, as what walks its tree would run out of stack.
const MAX_DEPTH: usize = 200;

impl Parser<'_> {
    fn token_is(&self, pos: usize, ty: TexTokenType, value: &str) -> bool {
        self.tokens.get(pos).is_some_and(|t| t.is(ty, value))
    }

    fn whitespace_len(&self, start: usize) -> usize {
        self.tokens
            .get(start..)
            .unwrap_or_default()
            .iter()
            .take_while(|t| matches!(t.ty, Space | Newline))
            .count()
    }

    fn primes(&self, start: usize) -> usize {
        self.tokens
            .get(start..)
            .unwrap_or_default()
            .iter()
            .take_while(|t| t.is(Element, "'"))
            .count()
    }

    /// `parseClosure`: nodes up to `closing` (or the end), returning the position after it. A missing `closing`
    /// is `None`, as every caller throws on it.
    fn closure(&mut self, start: usize, closing: Option<&TexToken>) -> Parsed {
        let mut results = Vec::new();
        let mut pos = start;
        while let Some(token) = self.tokens.get(pos) {
            if closing.is_some_and(|c| c == token) {
                break;
            }
            let (res, next) = self.expr(pos)?;
            pos = next;
            if is_space(&res) && res.head().value.replace(' ', "").is_empty() {
                continue;
            }
            results.push(res);
        }
        if pos >= self.tokens.len() && closing.is_some() {
            return None;
        }
        let mut styled = process_styled_parts(results);
        let node = if styled.len() == 1 {
            styled.remove(0)
        } else {
            TexNode::Group(styled)
        };
        Some((node, pos + 1))
    }

    /// `parseNextExpr`: a base with its primes, subscript and superscript.
    fn expr(&mut self, start: usize) -> Parsed {
        let (base, mut pos) = self.expr_without_scripts(start)?;
        let mut sub = None;
        let mut sup = None;
        let mut primes = self.primes(pos);
        pos += primes;
        if self.token_is(pos, Control, "_") {
            let (s, next) = self.expr_without_scripts(pos + 1)?;
            sub = Some(s);
            pos = next;
            let more = self.primes(pos);
            primes += more;
            pos += more;
            if self.token_is(pos, Control, "^") {
                let (s, next) = self.expr_without_scripts(pos + 1)?;
                sup = Some(s);
                pos = next;
                if self.primes(pos) > 0 {
                    return None; // double superscript
                }
            }
        } else if self.token_is(pos, Control, "^") {
            let (s, next) = self.expr_without_scripts(pos + 1)?;
            sup = Some(s);
            pos = next;
            if self.primes(pos) > 0 {
                return None;
            }
            if self.token_is(pos, Control, "_") {
                let (s, next) = self.expr_without_scripts(pos + 1)?;
                sub = Some(s);
                pos = next;
                if self.primes(pos) > 0 {
                    return None;
                }
            }
        }
        if sub.is_none() && sup.is_none() && primes == 0 {
            return Some((base, pos));
        }
        let sup = if primes > 0 {
            let mut items: Vec<TexNode> = (0..primes)
                .map(|_| TexNode::Terminal(TexToken::new(Element, "'")))
                .chain(sup)
                .collect();
            if items.len() == 1 {
                items.pop()
            } else {
                Some(TexNode::Group(items))
            }
        } else {
            sup
        };
        let node = TexNode::SupSub {
            base: Box::new(base),
            sup: sup.map(Box::new),
            sub: sub.map(Box::new),
        };
        Some((node, pos))
    }

    /// `parseNextExprWithoutSupSub`.
    fn expr_without_scripts(&mut self, start: usize) -> Parsed {
        if self.depth == MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let parsed = self.expr_inside(start);
        self.depth -= 1;
        parsed
    }

    fn expr_inside(&mut self, start: usize) -> Parsed {
        let first = self.tokens.get(start)?;
        match first.ty {
            Element | Literal | TexTokenType::Comment | Space | Newline => {
                Some((TexNode::Terminal(first.clone()), start + 1))
            }
            Command => {
                let name = first.value.get(1..).unwrap_or_default();
                if IGNORED_COMMANDS.contains(&name) {
                    return self.expr_without_scripts(start + 1);
                }
                match first.value.as_str() {
                    "\\begin" => self.begin_end(start),
                    "\\left" => self.left_right(start),
                    "\\end" | "\\right" => None,
                    _ => self.command(start),
                }
            }
            Control => match first.value.as_str() {
                "{" => self.closure(start + 1, Some(&TexToken::new(Control, "}"))),
                "\\\\" | "\\!" | "\\," | "\\:" | "\\;" | "\\>" | "\\ " | "~" => {
                    Some((TexNode::Terminal(first.clone()), start + 1))
                }
                // `_1` and `^2` are valid: the base is empty
                "_" | "^" => Some((TexNode::Terminal(EMPTY.clone()), start)),
                "&" if self.alignment_depth > 0 => {
                    Some((TexNode::Terminal(first.clone()), start + 1))
                }
                _ => None,
            },
            TexTokenType::Empty | TexTokenType::Unknown => None,
        }
    }

    /// `parseCommandExpr`.
    fn command(&mut self, start: usize) -> Parsed {
        let head = self.tokens.get(start)?.clone();
        let name = head.value.get(1..).unwrap_or_default();
        let pos = start + 1;
        if BINARY_COMMANDS.contains(&name) {
            let (arg1, pos1) = self.next_arg(pos)?;
            let (arg2, pos2) = self.next_arg(pos1)?;
            return Some((
                TexNode::FuncCall {
                    head,
                    args: vec![arg1, arg2],
                    data: None,
                },
                pos2,
            ));
        }
        if !UNARY_COMMANDS.contains(&name) {
            return Some((TexNode::Terminal(head), pos));
        }
        if pos >= self.tokens.len() {
            return None;
        }
        match head.value.as_str() {
            "\\sqrt" if self.token_is(pos, Element, "[") => {
                let (exponent, pos1) = self.closure(pos + 1, Some(&TexToken::new(Element, "]")))?;
                let (arg, pos2) = self.next_arg(pos1)?;
                Some((
                    TexNode::FuncCall {
                        head,
                        args: vec![arg],
                        data: Some(Box::new(exponent)),
                    },
                    pos2,
                ))
            }
            "\\text" => {
                if pos + 2 >= self.tokens.len() {
                    return None;
                }
                let literal = self.tokens.get(pos + 1)?;
                (self.token_is(pos, Control, "{")
                    && literal.ty == Literal
                    && self.token_is(pos + 2, Control, "}"))
                .then(|| (TexNode::Text(literal.clone()), pos + 3))
            }
            "\\displaylines" => {
                if !self.token_is(pos, Control, "{") {
                    return None;
                }
                let (matrix, next) = self.aligned(pos + 1, &TexToken::new(Control, "}"))?;
                let linebreak = TexNode::Terminal(TexToken::new(Control, "\\\\"));
                let rows = matrix.len();
                let mut items = Vec::new();
                for (i, row) in matrix.into_iter().enumerate() {
                    items.extend(row);
                    if i + 1 != rows {
                        items.push(linebreak.clone());
                    }
                }
                Some((
                    TexNode::FuncCall {
                        head,
                        args: vec![TexNode::Group(items)],
                        data: None,
                    },
                    next,
                ))
            }
            _ => {
                let (arg, next) = self.next_arg(pos)?;
                Some((
                    TexNode::FuncCall {
                        head,
                        args: vec![arg],
                        data: None,
                    },
                    next,
                ))
            }
        }
    }

    /// `parseNextArg`: the next node that isn't white space, so `\frac{12} 3` takes the 3.
    fn next_arg(&mut self, start: usize) -> Parsed {
        let mut pos = start;
        while pos < self.tokens.len() {
            let (node, next) = self.expr_without_scripts(pos)?;
            pos = next;
            if !is_space(&node) {
                return Some((node, pos));
            }
        }
        None
    }

    fn delimiter(&self, pos: usize) -> Option<TexToken> {
        let token = self.tokens.get(pos)?;
        let ok = match token.ty {
            Element => DELIMITER_ELEMENTS.contains(&token.value.as_str()),
            Command => DELIMITER_COMMANDS.contains(&token.value.get(1..).unwrap_or_default()),
            _ => false,
        };
        ok.then(|| token.clone())
    }

    /// `parseLeftRightExpr`.
    fn left_right(&mut self, start: usize) -> Parsed {
        let mut pos = start + 1;
        pos += self.whitespace_len(pos);
        let left = self.delimiter(pos)?;
        pos += 1;
        let (body, next) = self.closure(pos, Some(&TexToken::new(Command, "\\right")))?;
        pos = next;
        pos += self.whitespace_len(pos);
        let right = self.delimiter(pos)?;
        pos += 1;
        let left = (left.value != ".").then_some(left);
        let right = (right.value != ".").then_some(right);
        Some((
            TexNode::LeftRight {
                body: Box::new(body),
                left,
                right,
            },
            pos,
        ))
    }

    /// The `{name}` after `\begin` or `\end`.
    fn env_name(&self, pos: usize) -> Option<String> {
        let name = self.tokens.get(pos + 1)?;
        (self.token_is(pos, Control, "{")
            && name.ty == Literal
            && self.token_is(pos + 2, Control, "}"))
        .then(|| name.value.clone())
    }

    /// `parseBeginEndExpr`.
    fn begin_end(&mut self, start: usize) -> Parsed {
        let mut pos = start + 1;
        let env = self.env_name(pos)?;
        pos += 3;
        let mut data = None;
        if env == "array" || env == "subarray" {
            pos += self.whitespace_len(pos);
            let (d, next) = self.next_arg(pos)?;
            data = Some(Box::new(d));
            pos = next;
        }
        let (matrix, end) = self.aligned(pos, &TexToken::new(Command, "\\end"))?;
        if self.env_name(end)? != env {
            return None;
        }
        Some((
            TexNode::BeginEnd {
                head: TexToken::new(Literal, env),
                matrix,
                data,
            },
            end + 3,
        ))
    }

    /// `parseAligned`: rows split at `\\`, cells at `&`.
    fn aligned(&mut self, start: usize, closing: &TexToken) -> Option<(Vec<Vec<TexNode>>, usize)> {
        self.alignment_depth += 1;
        let pos = start + self.whitespace_len(start);
        let (closure, pos) = self.closure(pos, Some(closing))?;
        let rows = match closure {
            TexNode::Group(mut items) => {
                while items.last().is_some_and(is_space) {
                    items.pop();
                }
                split(items, |n| n.is_terminal(Control, "\\\\"))
                    .into_iter()
                    .map(|row| {
                        split(row, |n| n.is_terminal(Control, "&"))
                            .into_iter()
                            .map(TexNode::Group)
                            .collect()
                    })
                    .collect()
            }
            other => vec![vec![other]],
        };
        self.alignment_depth -= 1;
        Some((rows, pos))
    }
}

/// `array_split`.
fn split(items: Vec<TexNode>, is_sep: impl Fn(&TexNode) -> bool) -> Vec<Vec<TexNode>> {
    let mut res = vec![Vec::new()];
    for item in items {
        if is_sep(&item) {
            res.push(Vec::new());
        } else if let Some(current) = res.last_mut() {
            current.push(item);
        }
    }
    res
}
