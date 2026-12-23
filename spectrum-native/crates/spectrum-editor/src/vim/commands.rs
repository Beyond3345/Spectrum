//! Vim's commands that change text: the operators, put, replace, join and the Normal and Visual
//! mode commands that aren't motions.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::{
    Await, Ctx, Op, Operator, Outcome, Register, SHIFT, T, Vim, VimMode, change_case, cursor,
    motion as m,
};

impl Vim {
    /// Commands that aren't motions or operators, in Normal mode.
    #[allow(clippy::too_many_lines)]
    pub(super) fn normal_command(&mut self, key: &str, ctx: &Ctx, out: &mut Outcome) -> bool {
        let text = ctx.text;
        let count = self.total_count();
        let at = self.cursor;
        let (ls, le) = (m::line_start(text, at), m::line_end(text, at));
        let chars_right = |n: usize| {
            let mut end = at;
            for _ in 0..n {
                if end < le {
                    end = m::next(text, end);
                }
            }
            end
        };
        match key {
            "x" | "s" => {
                let end = chars_right(count);
                let op = if key == "x" {
                    Operator::Delete
                } else {
                    Operator::Change
                };
                if end > at || key == "s" {
                    self.operate(op, at..end, false, ctx, out);
                }
            }
            "X" => {
                let mut start = at;
                for _ in 0..count {
                    if start > ls {
                        start = m::prev(text, start);
                    }
                }
                if start < at {
                    self.operate(Operator::Delete, start..at, false, ctx, out);
                }
            }
            "D" | "C" => {
                let op = if key == "D" {
                    Operator::Delete
                } else {
                    Operator::Change
                };
                self.operate(op, at..le, false, ctx, out);
            }
            "S" => {
                self.operate(Operator::Change, ls..le, true, ctx, out);
            }
            "Y" => {
                let last = (m::line_index(text, at) + count - 1).min(m::line_count(text) - 1);
                let end = m::line_end(text, m::line_offset(text, last));
                self.operate(Operator::Yank, ls..end, true, ctx, out);
            }
            "p" | "P" => self.put(key == "p", count, ctx, out),
            "~" => {
                let end = chars_right(count);
                let swapped = change_case(Operator::Toggle, &text[at..end]);
                let after = if end < le {
                    at + swapped.len()
                } else {
                    at + m::prev(&swapped, swapped.len())
                };
                out.ops.push(Op::Edit {
                    edits: vec![(at..end, swapped)],
                    cursor: after,
                });
            }
            "J" => self.join(count.max(2), ctx, out),
            "i" | "a" | "I" | "A" => {
                let to = match key {
                    "i" => at,
                    "a" => {
                        if le > ls {
                            m::next(text, at)
                        } else {
                            at
                        }
                    }
                    "I" => m::first_non_blank(text, at),
                    _ => le,
                };
                self.enter_insert(to, out);
            }
            "o" | "O" => {
                let indent: String = text[ls..le]
                    .chars()
                    .take_while(|c| *c == ' ' || *c == '\t')
                    .collect();
                out.ops.push(Op::BeginGroup);
                let (at, insert, cursor) = if key == "o" {
                    (le, format!("\n{indent}"), le + 1 + indent.len())
                } else {
                    (ls, format!("{indent}\n"), ls + indent.len())
                };
                out.ops.push(Op::Edit {
                    edits: vec![(at..at, insert)],
                    cursor,
                });
                self.mode = VimMode::Insert;
            }
            "ctrl-d" | "ctrl-u" | "ctrl-f" | "ctrl-b" => {
                let lines = if key.ends_with('d') || key.ends_with('u') {
                    ctx.page / 2
                } else {
                    ctx.page.saturating_sub(2)
                }
                .max(1);
                let line = m::line_index(text, at);
                let line = if key.ends_with('d') || key.ends_with('f') {
                    (line + lines).min(m::line_count(text) - 1)
                } else {
                    line.saturating_sub(lines)
                };
                let to = m::first_non_blank(text, m::line_offset(text, line));
                out.ops.push(cursor(to));
            }
            _ => {
                self.reset_pending();
                // ⌘ and Alt keys, and anything else, go to the editor's own bindings
                if key.chars().count() != 1 {
                    return true;
                }
                // `%`, `;` and `,` are here with nothing to go to
                if !"%;,".contains(key) {
                    self.unsupported(key.to_owned());
                }
                return false;
            }
        }
        self.after_command();
        false
    }

    /// A finished command: a change is kept for `.`.
    pub(super) fn after_command(&mut self) {
        if self.mode == VimMode::Normal && !self.replaying && !self.recording.keys.is_empty() {
            self.last_change = std::mem::take(&mut self.recording);
        }
        self.reset_pending();
    }

    pub(super) fn enter_insert(&mut self, at: usize, out: &mut Outcome) {
        out.ops.push(cursor(at));
        out.ops.push(Op::BeginGroup);
        self.mode = VimMode::Insert;
        self.reset_pending();
    }

    pub(super) fn leave_visual(&mut self) {
        self.mode = VimMode::Normal;
    }

    /// The text the visual selection covers: inclusive of the cursor's character, or whole lines.
    pub(super) fn visual_range(&self, text: &str) -> Range<usize> {
        let (a, b) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        if self.mode == VimMode::VisualLine {
            m::line_start(text, a)..m::line_end(text, b)
        } else {
            a..m::next(text, b).min(text.len())
        }
    }

    pub(super) fn visual_select(&self, text: &str) -> Op {
        let range = self.visual_range(text);
        if self.cursor >= self.anchor {
            Op::Select {
                anchor: range.start,
                head: range.end,
            }
        } else {
            Op::Select {
                anchor: range.end,
                head: range.start,
            }
        }
    }

    pub(super) fn visual_command(&mut self, key: &str, ctx: &Ctx, out: &mut Outcome) {
        let text = ctx.text;
        let range = self.visual_range(text);
        let linewise = self.mode == VimMode::VisualLine;
        match key {
            "x" | "s" | "X" | "D" | "C" | "S" | "R" | "Y" | "~" | "u" | "U" => {
                self.leave_visual();
                let op = match key {
                    "x" | "X" | "D" => Operator::Delete,
                    "Y" => Operator::Yank,
                    "~" => Operator::Toggle,
                    "u" => Operator::Lower,
                    "U" => Operator::Upper,
                    _ => Operator::Change,
                };
                // these take whole lines
                let lines = "XDCSRY".contains(key);
                let range = if lines {
                    m::line_start(text, range.start)..m::line_end(text, range.end)
                } else {
                    range
                };
                self.operate(op, range, linewise || lines, ctx, out);
            }
            "J" => {
                self.leave_visual();
                self.cursor = range.start;
                let lines = m::line_index(text, range.end) - m::line_index(text, range.start) + 1;
                self.join(lines.max(2), ctx, out);
            }
            "p" | "P" => {
                self.leave_visual();
                let reg = self.read_register(ctx);
                let mut insert = reg.text.clone();
                if reg.linewise && !linewise {
                    insert = format!("\n{insert}\n");
                }
                self.store(
                    Register {
                        text: text[range.clone()].to_owned(),
                        linewise,
                    },
                    false,
                );
                out.ops.push(Op::Edit {
                    edits: vec![(range.clone(), insert)],
                    cursor: range.start,
                });
            }
            "r" => self.awaiting = Await::Replace,
            "I" | "A" => {
                self.leave_visual();
                let to = if key == "I" { range.start } else { range.end };
                self.enter_insert(to, out);
            }
            _ => {}
        }
        if key != "r" {
            self.reset_pending();
        }
    }

    /// Starts the operator these keys name, or carries it out: on the selection, or on whole lines
    /// when its key comes twice (`dd`, `gUU`, `gUgU`). False when they name none.
    pub(super) fn operate_with(&mut self, keys: &str, ctx: &Ctx, out: &mut Outcome) -> bool {
        let text = ctx.text;
        // `zf` has no such form: its `f` finds a character
        if let Some(op) = self
            .operator
            .filter(|op| op.name() == keys || op.name()[1..] == *keys && keys != "f")
        {
            let first = m::line_start(text, self.cursor);
            let last = (m::line_index(text, self.cursor) + self.total_count() - 1)
                .min(m::line_count(text) - 1);
            let end = m::line_end(text, m::line_offset(text, last));
            self.finish(op, first..end, true, ctx, out);
            return true;
        }
        let Some(op) = Operator::named(keys) else {
            return false;
        };
        if matches!(self.mode, VimMode::Visual | VimMode::VisualLine) {
            if matches!(op, Operator::Unsupported(_)) {
                self.unsupported(keys.to_owned());
                return true;
            }
            let range = self.visual_range(text);
            let linewise = self.mode == VimMode::VisualLine;
            self.leave_visual();
            self.operate(op, range, linewise, ctx, out);
            self.reset_pending();
        } else if self.operator.is_some() {
            self.cancel();
        } else {
            self.operator = Some(op);
            self.op_count = self.count.take();
        }
        true
    }

    /// Carries out the pending operator and ends the command; a change is kept for `.`.
    pub(super) fn finish(
        &mut self,
        op: Operator,
        range: Range<usize>,
        linewise: bool,
        ctx: &Ctx,
        out: &mut Outcome,
    ) {
        self.operate(op, range, linewise, ctx, out);
        if matches!(op, Operator::Yank | Operator::Unsupported(_)) {
            self.cancel();
        } else {
            self.after_command();
        }
    }

    /// Carries out an operator on a range (whole lines when `linewise`: the range runs from the
    /// first line's start to the last line's end, without its break).
    #[allow(clippy::too_many_lines)]
    pub(super) fn operate(
        &mut self,
        op: Operator,
        range: Range<usize>,
        linewise: bool,
        ctx: &Ctx,
        out: &mut Outcome,
    ) {
        let text = ctx.text;
        let taken = Register {
            text: text[range.clone()].to_owned(),
            linewise,
        };
        match op {
            Operator::Yank => {
                self.store(taken, true);
                let to = if linewise {
                    self.cursor
                        .min(range.start.max(m::line_start(text, self.cursor)))
                } else {
                    range.start
                };
                self.cursor = to;
                out.ops.push(cursor(to));
            }
            Operator::Delete => {
                self.store(taken, false);
                let removed = if linewise {
                    // the line break goes too: the one after, or before the last line
                    if range.end < text.len() {
                        range.start..range.end + 1
                    } else {
                        range.start.saturating_sub(usize::from(range.start > 0))..range.end
                    }
                } else {
                    range.clone()
                };
                let after: String = format!("{}{}", &text[..removed.start], &text[removed.end..]);
                let at = removed.start.min(after.len());
                let at = if linewise {
                    m::first_non_blank(&after, m::line_start(&after, at.min(after.len())))
                } else {
                    at.min(m::last_char(&after, at))
                };
                out.ops.push(Op::Edit {
                    edits: vec![(removed, String::new())],
                    cursor: at,
                });
            }
            Operator::Change => {
                self.store(taken, false);
                out.ops.push(Op::BeginGroup);
                let (removed, at) = if linewise {
                    // the lines' text goes, their indent stays
                    let indent = text[range.clone()]
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .map(char::len_utf8)
                        .sum::<usize>();
                    (range.start + indent..range.end, range.start + indent)
                } else {
                    (range.clone(), range.start)
                };
                out.ops.push(Op::Edit {
                    edits: vec![(removed, String::new())],
                    cursor: at,
                });
                self.mode = VimMode::Insert;
            }
            Operator::Lower | Operator::Upper | Operator::Toggle => {
                let changed = change_case(op, &text[range.clone()]);
                let at = if linewise && range.start == m::line_start(text, self.cursor) {
                    self.cursor
                } else {
                    range.start
                };
                out.ops.push(Op::Edit {
                    edits: vec![(range, changed)],
                    cursor: at,
                });
            }
            Operator::Unsupported(name) => {
                self.message = Some((T::VimNotACommand, name.to_owned()));
            }
            Operator::Indent | Operator::Outdent => {
                let first = m::line_index(text, range.start);
                let last = m::line_index(
                    text,
                    range.end.saturating_sub(usize::from(
                        range.end > range.start && !linewise && text[..range.end].ends_with('\n'),
                    )),
                );
                let mut edits = Vec::new();
                for line in first..=last {
                    let s = m::line_offset(text, line);
                    let e = m::line_end(text, s);
                    if op == Operator::Indent {
                        if e > s {
                            edits.push((s..s, SHIFT.to_owned()));
                        }
                    } else {
                        let spaces = text[s..e]
                            .bytes()
                            .take(SHIFT.len())
                            .take_while(|b| *b == b' ')
                            .count();
                        let n = if text[s..e].starts_with('\t') {
                            1
                        } else {
                            spaces
                        };
                        if n > 0 {
                            edits.push((s..s + n, String::new()));
                        }
                    }
                }
                let start = m::line_offset(text, first);
                let shift: isize = edits
                    .first()
                    .filter(|(r, _)| r.start == start)
                    .map_or(0, |(r, t)| t.len().cast_signed() - r.len().cast_signed());
                let line_end = m::line_end(text, start);
                let fnb = m::first_non_blank(text, start);
                let cursor_at = fnb
                    .saturating_add_signed(shift)
                    .min((line_end.cast_signed() + shift).max(0).cast_unsigned());
                out.ops.push(Op::Edit {
                    edits,
                    cursor: cursor_at,
                });
            }
        }
    }

    /// Keeps what was taken: in the named register, or the unnamed one and `0` (yank), `1`–`9`
    /// (deleted lines) or `-` (a small delete). `+` and `*` go to the system clipboard.
    pub(super) fn store(&mut self, taken: Register, yank: bool) {
        match self.register.take() {
            Some('_') => {}
            Some(c @ 'a'..='z') => {
                self.registers.insert(c, taken.clone());
                self.registers.insert('"', taken);
            }
            Some(c @ 'A'..='Z') => {
                let entry = self.registers.entry(c.to_ascii_lowercase()).or_default();
                entry.text.push_str(&taken.text);
                entry.linewise |= taken.linewise;
                let joined = entry.clone();
                self.registers.insert('"', joined);
            }
            Some('+' | '*') => {
                let text = if taken.linewise {
                    format!("{}\n", taken.text)
                } else {
                    taken.text.clone()
                };
                self.to_clipboard = Some(text);
                self.registers.insert('"', taken);
            }
            _ => {
                if yank {
                    self.registers.insert('0', taken.clone());
                } else if taken.linewise || taken.text.contains('\n') {
                    for n in (1..9).rev() {
                        if let Some(r) = self.registers.get(&char::from(b'0' + n)).cloned() {
                            self.registers.insert(char::from(b'1' + n), r);
                        }
                    }
                    self.registers.insert('1', taken.clone());
                } else {
                    self.registers.insert('-', taken.clone());
                }
                self.registers.insert('"', taken);
            }
        }
    }

    /// The register `p` reads: the named one, the clipboard for `+` and `*`, else the unnamed.
    pub(super) fn read_register(&mut self, ctx: &Ctx) -> Register {
        match self.register.take() {
            Some('+' | '*') => {
                let text = (ctx.clipboard)().unwrap_or_default();
                Register {
                    linewise: text.ends_with('\n'),
                    text: text.trim_end_matches('\n').to_owned(),
                }
            }
            Some(c) => self
                .registers
                .get(&c.to_ascii_lowercase())
                .cloned()
                .unwrap_or_default(),
            None => self.registers.get(&'"').cloned().unwrap_or_default(),
        }
    }

    pub(super) fn put(&mut self, after: bool, count: usize, ctx: &Ctx, out: &mut Outcome) {
        let text = ctx.text;
        let reg = self.read_register(ctx);
        if reg.text.is_empty() && !reg.linewise {
            return;
        }
        let at = self.cursor;
        if reg.linewise {
            let block = vec![reg.text.as_str(); count].join("\n");
            let (insert_at, insert, first) = if after {
                let le = m::line_end(text, at);
                (le, format!("\n{block}"), le + 1)
            } else {
                let ls = m::line_start(text, at);
                (ls, format!("{block}\n"), ls)
            };
            let cursor_at = first + block.len() - block.trim_start_matches([' ', '\t']).len();
            out.ops.push(Op::Edit {
                edits: vec![(insert_at..insert_at, insert)],
                cursor: cursor_at,
            });
        } else {
            let block = reg.text.repeat(count);
            let insert_at = if after && m::line_end(text, at) > at {
                m::next(text, at)
            } else {
                at
            };
            let cursor_at = insert_at + m::prev(&block, block.len());
            out.ops.push(Op::Edit {
                edits: vec![(insert_at..insert_at, block)],
                cursor: cursor_at,
            });
        }
    }

    pub(super) fn replace_chars(&mut self, with: &str, ctx: &Ctx, out: &mut Outcome) {
        let text = ctx.text;
        if matches!(self.mode, VimMode::Visual | VimMode::VisualLine) {
            let range = self.visual_range(text);
            self.leave_visual();
            let replaced: String = text[range.clone()]
                .graphemes(true)
                .map(|c| if c == "\n" { "\n" } else { with })
                .collect();
            out.ops.push(Op::Edit {
                edits: vec![(range.clone(), replaced)],
                cursor: range.start,
            });
            return;
        }
        let count = self.total_count();
        let le = m::line_end(text, self.cursor);
        let mut end = self.cursor;
        for _ in 0..count {
            if end >= le {
                return;
            }
            end = m::next(text, end);
        }
        let replacement = with.repeat(count);
        let cursor_at = self.cursor + replacement.len() - with.len();
        out.ops.push(Op::Edit {
            edits: vec![(self.cursor..end, replacement)],
            cursor: cursor_at,
        });
        self.after_command();
    }

    /// `J`: joins `lines` lines into one, with a space where the break was.
    pub(super) fn join(&mut self, lines: usize, ctx: &Ctx, out: &mut Outcome) {
        let text = ctx.text;
        let mut edits = Vec::new();
        let mut line_end = m::line_end(text, self.cursor);
        let mut cursor_at = line_end;
        for i in 0..lines - 1 {
            if line_end >= text.len() {
                break;
            }
            let next_start = line_end + 1;
            let next_end = m::line_end(text, next_start);
            let blank =
                text[next_start..next_end].len() - text[next_start..next_end].trim_start().len();
            let rest = &text[next_start + blank..next_end];
            let trailing =
                text[..line_end].len() - text[..line_end].trim_end_matches([' ', '\t']).len();
            let sep = if rest.is_empty() || rest.starts_with(')') || trailing > 0 {
                ""
            } else {
                " "
            };
            if i == 0 {
                cursor_at = line_end;
            }
            edits.push((line_end..next_start + blank, sep.to_owned()));
            line_end = next_end;
        }
        if edits.is_empty() {
            return;
        }
        out.ops.push(Op::Edit {
            edits,
            cursor: cursor_at,
        });
        self.after_command();
    }
}
