//! Vim's motions as targets with their kind, text objects, and search.

use std::ops::Range;

use super::{
    Change, Ctx, FindChar, Kind, Operator, Outcome, T, Target, Vim, VimMode, cursor, motion as m,
};

impl Vim {
    /// The motion a key names, from the cursor, with the count.
    #[allow(clippy::too_many_lines)]
    pub(super) fn motion(&mut self, key: &str, ctx: &Ctx) -> Option<Target> {
        let text = ctx.text;
        let count = self.total_count();
        let at = self.cursor;
        let repeat = |f: &dyn Fn(usize) -> usize| (0..count).fold(at, |p, _| f(p));
        let ls = m::line_start(text, at);
        let target = match key {
            "h" | "left" | "backspace" => Target {
                to: (0..count).fold(at, |p, _| if p > ls { m::prev(text, p) } else { p }),
                kind: Kind::Exclusive,
            },
            "l" | "right" | "space" | " " => {
                let le = m::line_end(text, at);
                let limit = if self.operator.is_some() || matches!(self.mode, VimMode::Visual) {
                    le
                } else {
                    m::last_char(text, at)
                };
                Target {
                    to: (0..count).fold(at, |p, _| {
                        if p < limit {
                            m::next(text, p).min(limit)
                        } else {
                            p
                        }
                    }),
                    kind: Kind::Exclusive,
                }
            }
            "j" | "k" | "down" | "up" | "ctrl-n" | "ctrl-p" | "+" | "-" | "enter" => {
                let down = matches!(key, "j" | "down" | "ctrl-n" | "+" | "enter");
                let line = m::line_index(text, at);
                let line = if down {
                    (line + count).min(m::line_count(text) - 1)
                } else {
                    line.saturating_sub(count)
                };
                // an operator with nowhere to go takes nothing
                if self.operator.is_some() && line == m::line_index(text, at) {
                    return None;
                }
                let to = if matches!(key, "+" | "-" | "enter") {
                    m::first_non_blank(text, m::line_offset(text, line))
                } else {
                    let goal = *self.goal.get_or_insert_with(|| m::column(text, at));
                    m::at_column(text, line, goal, false)
                };
                return Some(Target {
                    to,
                    kind: Kind::Linewise,
                });
            }
            "0" | "home" => Target {
                to: ls,
                kind: Kind::Exclusive,
            },
            "^" => Target {
                to: m::first_non_blank(text, at),
                kind: Kind::Exclusive,
            },
            "$" | "end" => {
                let line = (m::line_index(text, at) + count - 1).min(m::line_count(text) - 1);
                let start = m::line_offset(text, line);
                let to = if self.operator.is_some() {
                    m::line_end(text, start)
                } else {
                    m::last_char(text, start)
                };
                Target {
                    to,
                    kind: if self.operator.is_some() {
                        Kind::Exclusive
                    } else {
                        Kind::Inclusive
                    },
                }
            }
            "w" | "W" => {
                let big = key == "W";
                // cw on a word changes to its end, as in Vim
                if self.operator == Some(Operator::Change)
                    && text[at..]
                        .chars()
                        .next()
                        .is_some_and(|c| !c.is_whitespace())
                {
                    let mut to = at;
                    for i in 0..count {
                        let from = if i == 0 { at } else { m::next(text, to) };
                        to = if text[from..]
                            .chars()
                            .next()
                            .is_some_and(|c| !c.is_whitespace())
                            && i == 0
                        {
                            m::word_object(text, from, big, false).end
                        } else {
                            m::word_object(text, m::word_forward(text, from, big), big, false).end
                        };
                    }
                    return Some(Target {
                        to,
                        kind: Kind::Exclusive,
                    });
                }
                let mut to = repeat(&|p| m::word_forward(text, p, big));
                // an operator stops at the line's end rather than taking the line break
                if self.operator.is_some() && m::line_index(text, to) > m::line_index(text, at) {
                    let le = m::line_end(text, at);
                    if to > le {
                        to = le;
                    }
                }
                Target {
                    to,
                    kind: Kind::Exclusive,
                }
            }
            "b" | "B" => Target {
                to: repeat(&|p| m::word_back(text, p, key == "B")),
                kind: Kind::Exclusive,
            },
            "e" | "E" => Target {
                to: repeat(&|p| m::word_end(text, p, key == "E")),
                kind: Kind::Inclusive,
            },
            "G" => {
                let line = self
                    .count
                    .map_or(m::line_count(text) - 1, |n| n.saturating_sub(1));
                let to = m::first_non_blank(
                    text,
                    m::line_offset(text, line.min(m::line_count(text) - 1)),
                );
                return Some(Target {
                    to,
                    kind: Kind::Linewise,
                });
            }
            "%" => Target {
                to: m::matching(text, at)?,
                kind: Kind::Inclusive,
            },
            "}" | "{" => Target {
                to: repeat(&|p| m::paragraph(text, p, key == "}")),
                kind: Kind::Exclusive,
            },
            ";" | "," => {
                let find = self.last_find?;
                let find = FindChar {
                    forward: find.forward == (key == ";"),
                    ..find
                };
                Target {
                    to: m::find_char(text, at, find.target, find.forward, find.till, count)?,
                    kind: if find.forward {
                        Kind::Inclusive
                    } else {
                        Kind::Exclusive
                    },
                }
            }
            _ => return None,
        };
        Some(target)
    }

    pub(super) fn find_motion(&mut self, find: FindChar, ctx: &Ctx, out: &mut Outcome) {
        let count = self.total_count();
        match m::find_char(
            ctx.text,
            self.cursor,
            find.target,
            find.forward,
            find.till,
            count,
        ) {
            Some(to) => {
                let kind = if find.forward {
                    Kind::Inclusive
                } else {
                    Kind::Exclusive
                };
                self.apply_motion(Target { to, kind }, ctx, out);
            }
            None => self.reset_pending(),
        }
    }

    /// Moves the cursor (or the visual end), or applies the pending operator up to the target.
    pub(super) fn apply_motion(&mut self, target: Target, ctx: &Ctx, out: &mut Outcome) {
        let text = ctx.text;
        if let Some(op) = self.operator {
            let (a, b) = (self.cursor.min(target.to), self.cursor.max(target.to));
            let (range, linewise) = match target.kind {
                Kind::Exclusive => (a..b, false),
                Kind::Inclusive => (a..m::next(text, b).min(text.len()), false),
                Kind::Linewise => (m::line_start(text, a)..m::line_end(text, b), true),
            };
            self.finish(op, range, linewise, ctx, out);
            return;
        }
        // a sideways motion forgets the column j and k aimed for
        if !matches!(target.kind, Kind::Linewise) {
            self.goal = None;
        }
        self.cursor = target.to;
        if matches!(self.mode, VimMode::Visual | VimMode::VisualLine) {
            out.ops.push(self.visual_select(text));
        } else {
            self.cursor = self.cursor.min(m::last_char(text, self.cursor));
            out.ops.push(cursor(self.cursor));
        }
        self.reset_pending();
        self.recording = Change::default();
    }

    /// A text object at the cursor (`w`, `W`, `p`, a bracket or a quote), and whether it is whole
    /// lines.
    pub(super) fn object(
        &self,
        key: &str,
        around: bool,
        ctx: &Ctx,
    ) -> Option<(Range<usize>, bool)> {
        let text = ctx.text;
        let at = self.cursor;
        let range = match key {
            "p" => return Some((m::paragraph_object(text, at, around), true)),
            "w" | "W" => Some(m::word_object(text, at, key == "W", around)),
            "(" | ")" | "b" => m::pair_object(text, at, '(', around),
            "{" | "}" | "B" => m::pair_object(text, at, '{', around),
            "[" | "]" => m::pair_object(text, at, '[', around),
            "<" | ">" => m::pair_object(text, at, '<', around),
            "\"" | "'" | "`" | "$" => m::quote_object(text, at, key.chars().next()?, around),
            _ => None,
        };
        range.map(|r| (r, false))
    }

    pub(super) fn take_object(
        &mut self,
        range: Range<usize>,
        linewise: bool,
        ctx: &Ctx,
        out: &mut Outcome,
    ) {
        if matches!(self.mode, VimMode::Visual | VimMode::VisualLine) {
            self.mode = if linewise {
                VimMode::VisualLine
            } else {
                VimMode::Visual
            };
            self.anchor = range.start;
            self.cursor = m::prev(ctx.text, range.end).max(range.start);
            out.ops.push(self.visual_select(ctx.text));
            self.reset_pending();
        } else if let Some(op) = self.operator {
            self.finish(op, range, linewise, ctx, out);
        }
    }

    /// `/`, `?`, `n`, `N`: the next match of a pattern (a regular expression, else the text itself),
    /// or the one as many on as the count says.
    pub(super) fn search(&mut self, pattern: &str, forward: bool, ctx: &Ctx, out: &mut Outcome) {
        if pattern.is_empty() {
            self.reset_pending();
            return;
        }
        self.last_search = Some((pattern.to_owned(), forward));
        // `^` and `$` are each line's
        let re = regex::Regex::new(&format!("(?m){pattern}"))
            .or_else(|_| regex::Regex::new(&regex::escape(pattern)));
        let Ok(re) = re else { return };
        let all: Vec<usize> = re.find_iter(ctx.text).map(|f| f.start()).collect();
        if all.is_empty() {
            self.message = Some((T::VimPatternNotFound, pattern.to_owned()));
            self.reset_pending();
            return;
        }
        let count = self.total_count();
        let to = if forward {
            all[(all.partition_point(|s| *s <= self.cursor) + count - 1) % all.len()]
        } else {
            let before = all.partition_point(|s| *s < self.cursor);
            all[(before + all.len() - count % all.len()) % all.len()]
        };
        let kind = Kind::Exclusive;
        self.apply_motion(Target { to, kind }, ctx, out);
    }
}
