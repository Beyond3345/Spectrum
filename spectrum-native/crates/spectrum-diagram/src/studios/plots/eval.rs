//! A bounded parser for arithmetic. Evaluation never executes source code.

use std::f64::consts::{E, PI};

#[derive(Clone, Copy, Debug, Default)]
pub struct Variables {
    pub x: f64,
    pub y: f64,
    pub t: f64,
}

#[derive(Clone, Debug)]
pub struct Expression(Node);

#[derive(Clone, Debug)]
enum Node {
    Constant(f64),
    Variable(u8),
    Negate(Box<Self>),
    Binary(u8, Box<Self>, Box<Self>),
    Call(Function, Vec<Self>),
    /// The first is not 0: the second, else the third.
    If(Box<[Self; 3]>),
}

#[derive(Clone, Copy, Debug)]
enum Function {
    Unary(fn(f64) -> f64),
    Binary(fn(f64, f64) -> f64),
    Fold(fn(f64, f64) -> f64),
}

impl Function {
    fn named(name: &str) -> Option<Self> {
        Some(Self::Unary(match name {
            "sin" => f64::sin,
            "cos" => f64::cos,
            "tan" => f64::tan,
            "sec" => |v| 1. / v.cos(),
            "csc" | "cosec" => |v| 1. / v.sin(),
            "cot" => |v| 1. / v.tan(),
            "asin" => f64::asin,
            "acos" => f64::acos,
            "atan" => f64::atan,
            "sinh" => f64::sinh,
            "cosh" => f64::cosh,
            "tanh" => f64::tanh,
            "exp" => f64::exp,
            "ln" | "log" => f64::ln,
            "log10" => f64::log10,
            "log2" => f64::log2,
            "sqrt" => f64::sqrt,
            "abs" => f64::abs,
            "floor" => f64::floor,
            "ceil" => f64::ceil,
            "round" => crate::format::js_round,
            "deg" => f64::to_degrees,
            "rad" => f64::to_radians,
            "int" => f64::trunc,
            "sign" => |v| if v == 0. { 0. } else { v.signum() },
            "pow" => return Some(Self::Binary(f64::powf)),
            "atan2" => return Some(Self::Binary(f64::atan2)),
            "mod" => return Some(Self::Binary(|a, b| a % b)),
            "min" => return Some(Self::Fold(f64::min)),
            "max" => return Some(Self::Fold(f64::max)),
            _ => return None,
        }))
    }
}

/// `n!`, of the whole part of `n`, as pgfmath takes it.
fn factorial(n: f64) -> f64 {
    let n = n.trunc();
    if (0. ..=170.).contains(&n) {
        std::iter::successors(Some(1.), |i| Some(i + 1.))
            .take_while(|i| *i <= n)
            .product()
    } else {
        f64::NAN
    }
}

impl Node {
    fn value(&self, variables: Option<Variables>) -> Option<f64> {
        let value = match self {
            Self::Constant(value) => *value,
            Self::Variable(name) => match name {
                b'x' => variables?.x,
                b'y' => variables?.y,
                _ => variables?.t,
            },
            Self::Negate(node) => -node.value(variables)?,
            Self::Binary(op, left, right) => {
                let (left, right) = (left.value(variables)?, right.value(variables)?);
                match op {
                    b'+' => left + right,
                    b'-' => left - right,
                    b'*' => left * right,
                    b'/' => left / right,
                    b'^' => left.powf(right),
                    _ => f64::from(match op {
                        b'<' => left < right,
                        b'>' => left > right,
                        b'l' => left <= right,
                        b'g' => left >= right,
                        #[allow(clippy::float_cmp, reason = "as the formula asks")]
                        b'=' => left == right,
                        #[allow(clippy::float_cmp, reason = "as the formula asks")]
                        b'!' => left != right,
                        b'&' => left != 0. && right != 0.,
                        _ => left != 0. || right != 0.,
                    }),
                }
            }
            Self::If(parts) => {
                let [when, then, other] = &**parts;
                let holds = when.value(variables)? != 0.;
                (if holds { then } else { other }).value(variables)?
            }
            Self::Call(function, args) => match (function, args.as_slice()) {
                (Function::Unary(call), [a]) => call(a.value(variables)?),
                (Function::Binary(call), [a, b]) => call(a.value(variables)?, b.value(variables)?),
                (Function::Fold(call), [first, rest @ ..]) => {
                    rest.iter().try_fold(first.value(variables)?, |a, b| {
                        Some(call(a, b.value(variables)?))
                    })?
                }
                _ => return None,
            },
        };
        value.is_finite().then_some(value)
    }
}

impl Expression {
    pub fn parse(text: &str) -> Option<Self> {
        Self::read(text).map(|(read, _)| read)
    }

    /// The formula, and what to write in it for pgfmath: where, how many bytes it replaces, and what.
    fn read(text: &str) -> Option<(Self, Vec<Edit>)> {
        // Bound both the recursive grammar and the depth of a left-associated chain.
        if text.len() > 16_384 {
            return None;
        }
        let mut parser = Parser {
            text,
            rest: text,
            budget: 256,
            edits: Vec::new(),
        };
        let tree = parser.expression(0)?;
        (parser.rest.trim().is_empty()).then_some((Self(tree), parser.edits))
    }

    pub fn evaluate(&self, variables: Variables) -> Option<f64> {
        self.0.value(Some(variables))
    }

    pub fn constant(text: &str) -> Option<f64> {
        Self::parse(text)?.0.value(None)
    }

    /// Samples include both endpoints. Undefined results are gaps and keep their x positions.
    pub fn sample(&self, from: f64, to: f64, count: u32) -> Vec<(f64, Option<f64>)> {
        domain(from, to, count)
            .map(|x| (x, self.evaluate(Variables { x, t: x, y: 0. })))
            .collect()
    }
}

/// A formula as pgfmath reads it: `2x` as `2*x`, `log` as `ln`, `X` as `x`. One that can't be read
/// stays as typed.
pub(crate) fn written(text: &str) -> String {
    let mut out = text.to_owned();
    if let Some((_, edits)) = Expression::read(text) {
        for (at, len, new) in edits.iter().rev() {
            out.replace_range(*at..at + len, new);
        }
    }
    out
}

pub fn evaluate(text: &str, x: f64) -> Option<f64> {
    Expression::parse(text)?.evaluate(Variables {
        x,
        ..Variables::default()
    })
}

pub(crate) fn domain(from: f64, to: f64, count: u32) -> impl Iterator<Item = f64> {
    let last = count.clamp(2, 10_000) - 1;
    (0..=last)
        .filter(move |_| from.is_finite() && to.is_finite())
        .map(move |i| {
            if i == last {
                to
            } else {
                let t = f64::from(i) / f64::from(last);
                (1. - t) * from + t * to
            }
        })
}

pub(crate) fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let value = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok().map(f64::from)?
    } else {
        text.parse::<f64>().ok()?
    };
    value.is_finite().then_some(value)
}

/// What to write in a formula: where, how many bytes it replaces, and the words.
type Edit = (usize, usize, String);

struct Parser<'a> {
    text: &'a str,
    rest: &'a str,
    budget: usize,
    edits: Vec<Edit>,
}

impl<'a> Parser<'a> {
    fn consume(&mut self) -> Option<()> {
        self.budget = self.budget.checked_sub(1)?;
        Some(())
    }

    fn peek(&mut self) -> Option<u8> {
        self.rest = self.rest.trim_start();
        self.rest.as_bytes().first().copied()
    }

    fn take(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.rest = &self.rest[1..];
            return true;
        }
        false
    }

    /// The operator ahead: its sign, how many bytes it takes, and how tightly it holds what is before
    /// it and after it, in pgfmath's order.
    fn operator(&mut self) -> Option<(u8, usize, u8, u8)> {
        let first = self.peek()?;
        let second = self.rest.as_bytes().get(1).copied();
        Some(match (first, second) {
            (b'?', _) => (b'?', 1, 1, 1),
            (b'&', Some(b'&')) | (b'|', Some(b'|')) => (first, 2, 2, 3),
            (b'<', Some(b'=')) => (b'l', 2, 4, 5),
            (b'>', Some(b'=')) => (b'g', 2, 4, 5),
            (b'=' | b'!', Some(b'=')) => (first, 2, 4, 5),
            (b'<' | b'>', _) => (first, 1, 4, 5),
            (b'+' | b'-', _) => (first, 1, 6, 7),
            (b'*' | b'/', _) => (first, 1, 8, 9),
            (b'^', _) => (first, 1, 10, 10),
            // a product written without its sign: 2x, 2(x+1), (x+1)(x-1), x(x+1)
            _ => {
                let read = &self.text[..self.text.len() - self.rest.len()];
                let after = read.trim_end().as_bytes().last()?;
                let number = after.is_ascii_digit() || matches!(after, b'.' | b')' | b'!');
                if first == b'(' || (first.is_ascii_alphabetic() && number) {
                    (b'*', 0, 8, 9)
                } else {
                    return None;
                }
            }
        })
    }

    fn prefix(&mut self, matches: impl Fn(u8) -> bool) -> &'a str {
        let end = self.rest.bytes().take_while(|&byte| matches(byte)).count();
        let (prefix, rest) = self.rest.split_at(end);
        self.rest = rest;
        prefix
    }

    fn expression(&mut self, minimum: u8) -> Option<Node> {
        self.consume()?;
        let mut left = if self.take(b'-') {
            Node::Negate(Box::new(self.expression(10)?))
        } else if self.take(b'+') {
            self.expression(10)?
        } else {
            self.atom()?
        };
        while let Some((op, len, binding, next)) = self.operator() {
            if binding < minimum {
                break;
            }
            if len == 0 {
                let at = self.text.len() - self.rest.len();
                self.edits.push((at, 0, "*".into()));
            }
            self.rest = &self.rest[len..];
            if op == b'?' {
                let then = self.expression(next)?;
                if !self.take(b':') {
                    return None;
                }
                let other = self.expression(next)?;
                left = Node::If(Box::new([left, then, other]));
                continue;
            }
            left = Node::Binary(op, Box::new(left), Box::new(self.expression(next)?));
        }
        Some(left)
    }

    fn atom(&mut self) -> Option<Node> {
        let mut atom = self.value()?;
        while self.peek() == Some(b'!') && self.rest.as_bytes().get(1) != Some(&b'=') {
            self.consume()?;
            self.rest = &self.rest[1..];
            atom = Node::Call(Function::Unary(factorial), vec![atom]);
        }
        Some(atom)
    }

    fn value(&mut self) -> Option<Node> {
        if self.take(b'(') {
            let value = self.expression(0)?;
            return self.take(b')').then_some(value);
        }
        let first = self.peek()?;
        if first.is_ascii_digit() || first == b'.' {
            return self.literal().map(Node::Constant);
        }
        let at = self.text.len() - self.rest.len();
        let typed = self.prefix(|b| b.is_ascii_alphanumeric() || b == b'_');
        let name = typed.to_ascii_lowercase();
        let own = match name.as_str() {
            "log" => "ln",
            "csc" => "cosec",
            same => same,
        };
        if own != typed {
            self.edits.push((at, typed.len(), own.into()));
        }
        match name.as_str() {
            "x" | "y" | "t" => Some(Node::Variable(first.to_ascii_lowercase())),
            "pi" => Some(Node::Constant(PI)),
            "e" => Some(Node::Constant(E)),
            "ifthenelse" => {
                if !self.take(b'(') {
                    return None;
                }
                let parts: [Node; 3] = self.arguments()?.try_into().ok()?;
                Some(Node::If(Box::new(parts)))
            }
            _ => {
                let function = Function::named(&name)?;
                if !self.take(b'(') {
                    return None;
                }
                let args = self.arguments()?;
                Some(Node::Call(function, args))
            }
        }
    }

    /// What is between a function's brackets, its closing one included.
    fn arguments(&mut self) -> Option<Vec<Node>> {
        let mut args = vec![self.expression(0)?];
        while self.take(b',') {
            args.push(self.expression(0)?);
        }
        self.take(b')').then_some(args)
    }

    fn literal(&mut self) -> Option<f64> {
        let start = self.rest;
        self.prefix(|b| b.is_ascii_digit() || b == b'.');
        // 2e3, and not 2e, which is twice e
        if let Some(power) = self.rest.strip_prefix(['e', 'E']) {
            let power = power.strip_prefix(['+', '-']).unwrap_or(power);
            if power.starts_with(|c: char| c.is_ascii_digit()) {
                self.rest = power;
                self.prefix(|b| b.is_ascii_digit());
            }
        }
        number(&start[..start.len() - self.rest.len()])
    }
}
