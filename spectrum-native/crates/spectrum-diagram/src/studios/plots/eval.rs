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
            "pow" => return Some(Self::Binary(f64::powf)),
            "atan2" => return Some(Self::Binary(f64::atan2)),
            "mod" => return Some(Self::Binary(|a, b| a % b)),
            "min" => return Some(Self::Fold(f64::min)),
            "max" => return Some(Self::Fold(f64::max)),
            _ => return None,
        }))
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
                    _ => left.powf(right),
                }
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
        // Bound both the recursive grammar and the depth of a left-associated chain.
        if text.len() > 16_384 {
            return None;
        }
        let mut parser = Parser {
            rest: text,
            budget: 256,
        };
        let tree = parser.expression(0)?;
        parser.rest.trim().is_empty().then_some(Self(tree))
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

struct Parser<'a> {
    rest: &'a str,
    budget: usize,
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

    fn prefix(&mut self, matches: impl Fn(u8) -> bool) -> &'a str {
        let end = self.rest.bytes().take_while(|&byte| matches(byte)).count();
        let (prefix, rest) = self.rest.split_at(end);
        self.rest = rest;
        prefix
    }

    fn expression(&mut self, minimum: u8) -> Option<Node> {
        self.consume()?;
        let mut left = if self.take(b'-') {
            Node::Negate(Box::new(self.expression(5)?))
        } else if self.take(b'+') {
            self.expression(5)?
        } else {
            self.atom()?
        };
        while let Some(op) = self.peek() {
            let (binding, next) = match op {
                b'+' | b'-' => (1, 2),
                b'*' | b'/' => (3, 4),
                b'^' => (5, 5),
                _ => break,
            };
            if binding < minimum {
                break;
            }
            self.rest = &self.rest[1..];
            left = Node::Binary(op, Box::new(left), Box::new(self.expression(next)?));
        }
        Some(left)
    }

    fn atom(&mut self) -> Option<Node> {
        if self.take(b'(') {
            let value = self.expression(0)?;
            return self.take(b')').then_some(value);
        }
        let first = self.peek()?;
        if first.is_ascii_digit() || first == b'.' {
            return self.literal().map(Node::Constant);
        }
        let name = self
            .prefix(|b| b.is_ascii_alphanumeric() || b == b'_')
            .to_ascii_lowercase();
        match name.as_str() {
            "x" | "y" | "t" => Some(Node::Variable(first.to_ascii_lowercase())),
            "pi" => Some(Node::Constant(PI)),
            "e" => Some(Node::Constant(E)),
            _ => {
                let function = Function::named(&name)?;
                if !self.take(b'(') {
                    return None;
                }
                let mut args = vec![self.expression(0)?];
                while self.take(b',') {
                    args.push(self.expression(0)?);
                }
                self.take(b')').then_some(Node::Call(function, args))
            }
        }
    }

    fn literal(&mut self) -> Option<f64> {
        let start = self.rest;
        self.prefix(|b| b.is_ascii_digit() || b == b'.');
        if self.rest.starts_with(['e', 'E']) {
            self.rest = &self.rest[1..];
            if self.rest.starts_with(['+', '-']) {
                self.rest = &self.rest[1..];
            }
            self.prefix(|b| b.is_ascii_digit());
        }
        number(&start[..start.len() - self.rest.len()])
    }
}
