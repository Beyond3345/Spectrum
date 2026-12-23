//! Vim's keys as a translation layer: a state machine that reads the text and the cursor and
//! answers with [`Op`]s (select, one transaction of edits, undo, save) that the view carries out
//! through its own commands. It never touches the buffer. No GPUI here.
//!
//! As far as 2.8's `@replit/codemirror-vim` went for writing: counts, registers (unnamed, `0`–`9`,
//! `-`, `a`–`z`/`A`–`Z`, `+`/`*` clipboard, `_`), motions (`h j k l w b e W B E 0 ^ $ gg G f F t T ;
//! , % { }` and Ctrl-d/u/f/b), operators `d c y > <` with motions, doubled and on text objects
//! (`iw aw iW aW ip ap`, brackets, quotes), `gu gU g~`, `x X s S r ~ J D C Y p P u` Ctrl-r `.`,
//! `i I a A o O`, `v V` and their operators, `/ ? n N * #`, and `:` commands (`ex`). The commands
//! Vim has and this doesn't are taken whole, with the keys that belong to them, and do nothing.

mod commands;
mod ex;
mod motion;
mod moves;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ops::Range;

use motion as m;
use spectrum_i18n::editor::Key as T;

/// The indent `>` and `<` add and take (the editor's four spaces).
const SHIFT: &str = "    ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimMode {
    Normal,
    Insert,
    Visual,
    VisualLine,
}

impl VimMode {
    /// The mode's name on the pill.
    pub fn label(self) -> T {
        match self {
            Self::Normal => T::VimNormal,
            Self::Insert => T::VimInsert,
            Self::Visual => T::VimVisual,
            Self::VisualLine => T::VimVisualLine,
        }
    }
}

/// What the view does for a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    /// Puts the cursor (or a selection) here.
    Select {
        anchor: usize,
        head: usize,
    },
    /// One transaction (ranges from before it), then the cursor at `cursor` (after it).
    Edit {
        edits: Vec<(Range<usize>, String)>,
        cursor: usize,
    },
    Undo,
    Redo,
    /// Opens and closes one undo step around an insert (`cw…` then Escape undoes at once).
    BeginGroup,
    EndGroup,
    /// Typing replayed by `.`.
    Type(String),
    Backspace,
    Newline,
    /// Puts text on the system clipboard (the `+` and `*` registers).
    Clipboard(String),
    /// Dispatches a GPUI action by name (`:w` saves with `spectrum::SaveFile`).
    Dispatch(&'static str),
}

/// What [`Vim::key`] needs to know about the editor.
pub(crate) struct Ctx<'a> {
    pub text: &'a str,
    /// The primary selection: where it was started, and the cursor.
    pub anchor: usize,
    pub cursor: usize,
    /// Reads the system clipboard's text: only `"+p` does.
    pub clipboard: &'a dyn Fn() -> Option<String>,
    /// Lines on screen, for Ctrl-d and Ctrl-f.
    pub page: usize,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// The key was Vim's; nothing else should see it.
    pub consumed: bool,
    pub ops: Vec<Op>,
    /// Keys to feed back one at a time, each after the last one's ops are done (`.`).
    pub replay: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Register {
    text: String,
    linewise: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operator {
    Delete,
    Change,
    Yank,
    Indent,
    Outdent,
    Lower,
    Upper,
    Toggle,
    /// One Vim has and this doesn't (`=`, `gq`): takes its motion, changes nothing and says so.
    Unsupported(&'static str),
}

impl Operator {
    /// As it is typed. Its last key again takes whole lines.
    fn name(self) -> &'static str {
        match self {
            Self::Delete => "d",
            Self::Change => "c",
            Self::Yank => "y",
            Self::Indent => ">",
            Self::Outdent => "<",
            Self::Lower => "gu",
            Self::Upper => "gU",
            Self::Toggle => "g~",
            Self::Unsupported(name) => name,
        }
    }

    /// The operator these keys name.
    fn named(keys: &str) -> Option<Self> {
        [
            Self::Delete,
            Self::Change,
            Self::Yank,
            Self::Indent,
            Self::Outdent,
            Self::Lower,
            Self::Upper,
            Self::Toggle,
        ]
        .into_iter()
        .chain(["=", "!", "gq", "gw", "g?", "g@", "zf"].map(Self::Unsupported))
        .find(|op| op.name() == keys)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Exclusive,
    Inclusive,
    Linewise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Await {
    None,
    Register,
    Find {
        forward: bool,
        till: bool,
    },
    Replace,
    G,
    Z,
    Object {
        around: bool,
    },
    /// The key a command this hasn't got takes: a mark's, a macro's.
    Unsupported(char),
    /// Replace mode, which this hasn't got: what is typed goes nowhere until Escape.
    ReplaceMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FindChar {
    target: char,
    forward: bool,
    till: bool,
}

/// How much text a Visual selection covered, so `.` can cover as much from the cursor.
#[derive(Clone, Copy, Debug)]
struct Extent {
    mode: VimMode,
    /// Line breaks between its ends.
    lines: usize,
    /// Characters from its start, or from its last line's start when it has several lines.
    chars: usize,
}

impl Extent {
    fn of(text: &str, mode: VimMode, a: usize, b: usize) -> Self {
        let (start, end) = (a.min(b), a.max(b));
        let mut at = start.max(m::line_start(text, end));
        let mut chars = 0;
        while at < end {
            at = m::next(text, at);
            chars += 1;
        }
        Self {
            mode,
            lines: m::line_index(text, end) - m::line_index(text, start),
            chars,
        }
    }

    /// Its last character when it starts at `at`: no further than the last line, or that line's end.
    fn end_from(self, text: &str, at: usize) -> usize {
        let line = (m::line_index(text, at) + self.lines).min(m::line_count(text) - 1);
        let mut to = if self.lines == 0 {
            at
        } else {
            m::line_offset(text, line)
        };
        let last = m::last_char(text, to);
        for _ in 0..self.chars {
            if to >= last {
                break;
            }
            to = m::next(text, to);
        }
        to.max(at)
    }
}

/// A change as `.` repeats it: its keys, and the selection they were pressed on.
#[derive(Clone, Debug, Default)]
struct Change {
    over: Option<Extent>,
    keys: Vec<String>,
}

/// One editor's Vim state.
#[derive(Debug)]
pub struct Vim {
    mode: VimMode,
    count: Option<usize>,
    /// The count typed before the operator.
    op_count: Option<usize>,
    register: Option<char>,
    operator: Option<Operator>,
    awaiting: Await,
    registers: HashMap<char, Register>,
    last_find: Option<FindChar>,
    last_search: Option<(String, bool)>,
    /// The column `j` and `k` aim for.
    goal: Option<usize>,
    /// Visual mode's fixed end and moving cursor.
    anchor: usize,
    cursor: usize,
    /// `:`, `/` or `?` and what is typed after it.
    command: Option<String>,
    /// What the pill says after a command: its words and the command or pattern they name.
    pub(crate) message: Option<(T, String)>,
    /// The change being made, and the last one, for `.`.
    recording: Change,
    last_change: Change,
    replaying: bool,
    /// Text a `"+` yank or delete puts on the system clipboard, sent with the key's ops.
    to_clipboard: Option<String>,
}

impl Default for Vim {
    fn default() -> Self {
        Self {
            mode: VimMode::Normal,
            count: None,
            op_count: None,
            register: None,
            operator: None,
            awaiting: Await::None,
            registers: HashMap::new(),
            last_find: None,
            last_search: None,
            goal: None,
            anchor: 0,
            cursor: 0,
            command: None,
            message: None,
            recording: Change::default(),
            last_change: Change::default(),
            replaying: false,
            to_clipboard: None,
        }
    }
}

/// Where a motion goes and how an operator takes the text up to it.
#[derive(Clone, Copy)]
struct Target {
    to: usize,
    kind: Kind,
}

impl Vim {
    pub fn mode(&self) -> VimMode {
        self.mode
    }

    /// Whether [`Vim::key`] reads the text for this key: not for typing in Insert mode.
    pub(crate) fn reads_text(&self, key: &str) -> bool {
        self.mode != VimMode::Insert || matches!(key, "escape" | "ctrl-[")
    }

    /// What the mode indicator shows after the mode: the command line, or the keys pending.
    pub fn pending(&self) -> String {
        if let Some(command) = &self.command {
            return command.clone();
        }
        let mut out = String::new();
        if let Some(r) = self.register {
            out.push('"');
            out.push(r);
        }
        for n in [self.op_count, self.count].into_iter().flatten() {
            out.push_str(&n.to_string());
        }
        if let Some(op) = self.operator {
            out.push_str(op.name());
        }
        out
    }

    /// While replaying `.`, typing is Vim's to carry out.
    pub(crate) fn set_replaying(&mut self, replaying: bool) {
        self.replaying = replaying;
    }

    fn reset_pending(&mut self) {
        self.count = None;
        self.op_count = None;
        self.register = None;
        self.operator = None;
        self.awaiting = Await::None;
    }

    fn total_count(&self) -> usize {
        self.op_count.unwrap_or(1) * self.count.unwrap_or(1)
    }

    /// Takes the selection from the view, which the mouse, a cut, an undo or an edit from elsewhere
    /// moves without Vim: text selected there is Visual mode, and a cursor alone ends it.
    pub(crate) fn follow(&mut self, ctx: &Ctx) {
        // `.` gives Visual mode a selection the view never shows
        if self.mode == VimMode::Insert || self.replaying {
            return;
        }
        let text = ctx.text;
        let visual = matches!(self.mode, VimMode::Visual | VimMode::VisualLine);
        let shown = Op::Select {
            anchor: ctx.anchor,
            head: ctx.cursor,
        };
        if visual
            && text.is_char_boundary(self.anchor)
            && text.is_char_boundary(self.cursor)
            && self.visual_select(text) == shown
        {
            return;
        }
        if ctx.anchor == ctx.cursor {
            if visual {
                self.leave_visual();
                self.reset_pending();
            }
            self.cursor = ctx.cursor.min(m::last_char(text, ctx.cursor));
            return;
        }
        // Visual mode's two ends are characters inside the selection, not the places around it
        let (start, end) = (ctx.anchor.min(ctx.cursor), ctx.anchor.max(ctx.cursor));
        let last = m::prev(text, end);
        let lines = self.mode == VimMode::VisualLine
            && start == m::line_start(text, start)
            && end == m::line_end(text, end);
        self.mode = if lines {
            VimMode::VisualLine
        } else {
            VimMode::Visual
        };
        (self.anchor, self.cursor) = if ctx.cursor > ctx.anchor {
            (start, last)
        } else {
            (last, start)
        };
        self.goal = None;
        self.reset_pending();
    }

    /// Handles one key: `h`, `$`, `escape`, `enter`, `backspace`, `ctrl-r`, …
    pub(crate) fn key(&mut self, key: &str, ctx: &Ctx) -> Outcome {
        if self.mode == VimMode::Insert {
            return self.insert_key(key, ctx);
        }
        self.follow(ctx);
        if self.command.is_some() {
            let mut out = self.command_key(key, ctx);
            if let Some(text) = self.to_clipboard.take() {
                out.ops.push(Op::Clipboard(text));
            }
            return out;
        }
        self.message = None;
        let (mode, anchor, head) = (self.mode, self.anchor, self.cursor);
        let visual = matches!(mode, VimMode::Visual | VimMode::VisualLine);
        if !self.replaying {
            self.recording.keys.push(key.to_owned());
        }
        let mut out = Outcome {
            consumed: true,
            ..Outcome::default()
        };
        let pass = self.normal_key(key, ctx, &mut out);
        if let Some(text) = self.to_clipboard.take() {
            out.ops.push(Op::Clipboard(text));
        }
        if pass {
            out.consumed = false;
            if self.recording.keys.last().is_some_and(|k| k == key) {
                self.recording.keys.pop();
            }
        }
        let changes = |op: &Op| matches!(op, Op::Edit { .. } | Op::BeginGroup);
        if visual && !self.replaying && out.ops.iter().any(changes) {
            let over = Some(Extent::of(ctx.text, mode, anchor, head));
            if self.mode == VimMode::Insert {
                self.recording.over = over;
            } else {
                // `J` has kept its keys already
                if !self.recording.keys.is_empty() {
                    self.last_change = std::mem::take(&mut self.recording);
                }
                self.last_change.over = over;
            }
        }
        if self.operator.is_none()
            && self.awaiting == Await::None
            && self.count.is_none()
            && self.register.is_none()
            && self.mode != VimMode::Insert
        {
            self.recording = Change::default();
        }
        out
    }

    fn insert_key(&mut self, key: &str, ctx: &Ctx) -> Outcome {
        let mut out = Outcome::default();
        if key == "escape" || key == "ctrl-[" {
            self.mode = VimMode::Normal;
            if !self.replaying {
                self.recording.keys.push("escape".into());
                self.last_change = std::mem::take(&mut self.recording);
            }
            out.consumed = true;
            out.ops.push(Op::EndGroup);
            let start = m::line_start(ctx.text, ctx.cursor);
            let back = if ctx.cursor > start {
                m::prev(ctx.text, ctx.cursor)
            } else {
                ctx.cursor
            };
            out.ops.push(cursor(back));
            return out;
        }
        if self.replaying {
            out.consumed = true;
            match key {
                "backspace" => out.ops.push(Op::Backspace),
                "enter" => out.ops.push(Op::Newline),
                text if !text.starts_with("ctrl-") && text.chars().count() == 1 => {
                    out.ops.push(Op::Type(text.to_owned()));
                }
                _ => {}
            }
        } else if key == "backspace" || key == "enter" || key.chars().count() == 1 {
            self.recording.keys.push(key.to_owned());
        }
        out
    }

    fn command_key(&mut self, key: &str, ctx: &Ctx) -> Outcome {
        let mut out = Outcome {
            consumed: true,
            ..Outcome::default()
        };
        // the pattern of `d/word` is part of what `.` repeats
        if self.operator.is_some() && !self.replaying {
            self.recording.keys.push(key.to_owned());
        }
        let Some(command) = self.command.as_mut() else {
            return out;
        };
        match key {
            "escape" | "ctrl-[" | "ctrl-c" => {
                self.command = None;
                self.cancel();
            }
            "backspace" => {
                command.pop();
                if command.is_empty() {
                    self.command = None;
                    self.cancel();
                }
            }
            "enter" => {
                let line = self.command.take().unwrap_or_default();
                if let Some(pattern) = line.strip_prefix('/') {
                    self.search(pattern, true, ctx, &mut out);
                } else if let Some(pattern) = line.strip_prefix('?') {
                    self.search(pattern, false, ctx, &mut out);
                } else if let Some(ex) = line.strip_prefix(':') {
                    ex::run(self, ex, ctx, &mut out);
                    // a command on the selected lines ends Visual mode, whether it changed them or not
                    if self.mode != VimMode::Normal {
                        self.leave_visual();
                        if !out.ops.iter().any(|op| {
                            matches!(
                                op,
                                Op::Select { .. } | Op::Edit { .. } | Op::Undo | Op::Redo
                            )
                        }) {
                            out.ops.push(cursor(self.cursor));
                        }
                    }
                }
            }
            text if text.chars().count() == 1 => command.push_str(text),
            "space" => command.push(' '),
            _ => {}
        }
        out
    }

    /// Drops the command begun, as Vim does at a key that can't go on with it.
    fn cancel(&mut self) {
        self.reset_pending();
        self.recording = Change::default();
    }

    fn unsupported(&mut self, keys: String) {
        self.message = Some((T::VimNotACommand, keys));
        self.cancel();
    }

    /// Returns true when the key isn't Vim's after all (Escape with nothing pending, keys with ⌘).
    #[allow(clippy::too_many_lines)]
    fn normal_key(&mut self, key: &str, ctx: &Ctx, out: &mut Outcome) -> bool {
        let text = ctx.text;
        let visual = matches!(self.mode, VimMode::Visual | VimMode::VisualLine);
        let one_char = key.chars().count() == 1;
        let ch = key.chars().next().unwrap_or(' ');
        match self.awaiting {
            Await::Register => {
                self.awaiting = Await::None;
                if one_char {
                    self.register = Some(ch);
                }
                return false;
            }
            Await::Find { forward, till } => {
                self.awaiting = Await::None;
                if one_char {
                    let find = FindChar {
                        target: ch,
                        forward,
                        till,
                    };
                    self.last_find = Some(find);
                    self.find_motion(find, ctx, out);
                } else {
                    self.reset_pending();
                }
                return false;
            }
            Await::Replace => {
                self.awaiting = Await::None;
                if one_char || key == "enter" {
                    let with = if key == "enter" {
                        "\n".to_owned()
                    } else {
                        key.to_owned()
                    };
                    self.replace_chars(&with, ctx, out);
                }
                self.reset_pending();
                return false;
            }
            Await::G => {
                self.awaiting = Await::None;
                let keys = format!("g{key}");
                match key {
                    _ if self.operate_with(&keys, ctx, out) => {}
                    "g" => {
                        let line = self.count.map_or(0, |n| n.saturating_sub(1));
                        let to = m::first_non_blank(text, m::line_offset(text, line));
                        self.apply_motion(
                            Target {
                                to,
                                kind: Kind::Linewise,
                            },
                            ctx,
                            out,
                        );
                    }
                    "e" | "E" => {
                        let mut to = self.cursor;
                        for _ in 0..self.total_count() {
                            to = m::word_end_back(text, to, key == "E");
                        }
                        self.apply_motion(
                            Target {
                                to,
                                kind: Kind::Inclusive,
                            },
                            ctx,
                            out,
                        );
                    }
                    // these take one more key
                    "r" | "'" | "`" => self.awaiting = Await::Unsupported(ch),
                    _ if one_char => self.unsupported(keys),
                    _ => self.reset_pending(),
                }
                return false;
            }
            Await::Z => {
                // zz, zt, zb: the view keeps the cursor in sight already
                self.awaiting = Await::None;
                if !self.operate_with(&format!("z{key}"), ctx, out) {
                    self.reset_pending();
                }
                return false;
            }
            Await::Unsupported(first) => {
                if one_char {
                    self.unsupported(format!("{first}{key}"));
                } else {
                    self.cancel();
                }
                return false;
            }
            Await::ReplaceMode => {
                if key == "escape" || key == "ctrl-[" {
                    self.cancel();
                } else {
                    self.message = Some((T::VimNotACommand, "R".into()));
                }
                return false;
            }
            Await::Object { around } => {
                self.awaiting = Await::None;
                if let Some((range, linewise)) = self.object(key, around, ctx) {
                    self.take_object(range, linewise, ctx, out);
                } else {
                    self.reset_pending();
                }
                return false;
            }
            Await::None => {}
        }

        // counts: 0 is a motion unless a count is being typed
        if let Some(d) = ch
            .to_digit(10)
            .filter(|d| one_char && (*d > 0 || self.count.is_some()))
        {
            self.count = Some(
                self.count
                    .unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(d as usize)
                    .min(99_999),
            );
            return false;
        }

        if let Some(target) = self.motion(key, ctx) {
            self.apply_motion(target, ctx, out);
            return false;
        }

        if self.operate_with(key, ctx, out) {
            return false;
        }

        if self.operator.is_some() && (key == "i" || key == "a") {
            self.awaiting = Await::Object { around: key == "a" };
            return false;
        }
        if visual && (key == "i" || key == "a") {
            self.awaiting = Await::Object { around: key == "a" };
            return false;
        }

        // after an operator only what gives it a range goes on: any other key drops it, and does nothing itself
        if self.operator.is_some() && one_char && !"fFtTg/?nN*#'`[]:".contains(ch) {
            self.cancel();
            return false;
        }

        let count = self.total_count();
        match key {
            "escape" | "ctrl-[" | "ctrl-c" => {
                let idle =
                    self.operator.is_none() && self.count.is_none() && self.register.is_none();
                if visual {
                    self.leave_visual();
                    out.ops.push(cursor(self.cursor));
                } else if idle {
                    self.reset_pending();
                    return true;
                }
                self.reset_pending();
            }
            "\"" => self.awaiting = Await::Register,
            "f" | "F" | "t" | "T" => {
                self.awaiting = Await::Find {
                    forward: key == "f" || key == "t",
                    till: key == "t" || key == "T",
                };
            }
            "g" => self.awaiting = Await::G,
            "z" => self.awaiting = Await::Z,
            "r" => self.awaiting = Await::Replace,
            "m" | "q" | "@" | "'" | "`" | "[" | "]" | "Z" => {
                self.awaiting = Await::Unsupported(ch);
            }
            "R" if !visual => {
                self.awaiting = Await::ReplaceMode;
                self.message = Some((T::VimNotACommand, "R".into()));
            }
            ":" => {
                self.command = Some(if visual { ":'<,'>" } else { ":" }.into());
                self.reset_pending();
            }
            // the operator, if any, waits for the pattern
            "/" | "?" => self.command = Some(key.into()),
            "n" | "N" => {
                if let Some((pattern, forward)) = self.last_search.clone() {
                    let forward = forward == (key == "n");
                    let saved = self.last_search.clone();
                    self.search(&pattern, forward, ctx, out);
                    self.last_search = saved;
                }
                self.reset_pending();
            }
            "*" | "#" => {
                let word = m::word_object(text, self.cursor, false, false);
                if !word.is_empty() {
                    let pattern = format!("\\b{}\\b", regex::escape(&text[word]));
                    self.search(&pattern, key == "*", ctx, out);
                }
                self.reset_pending();
            }
            "u" if !visual => {
                for _ in 0..count {
                    out.ops.push(Op::Undo);
                }
                self.reset_pending();
            }
            "ctrl-r" => {
                for _ in 0..count {
                    out.ops.push(Op::Redo);
                }
                self.reset_pending();
            }
            "." => {
                out.replay.clone_from(&self.last_change.keys);
                // a change made to a selection is made to as much text from the cursor
                if let Some(over) = self.last_change.over.filter(|_| !visual) {
                    self.anchor = self.cursor;
                    self.cursor = over.end_from(text, self.cursor);
                    self.mode = over.mode;
                }
                self.recording = Change::default();
                self.reset_pending();
            }
            "v" | "V" => {
                let mode = if key == "v" {
                    VimMode::Visual
                } else {
                    VimMode::VisualLine
                };
                if self.mode == mode {
                    self.leave_visual();
                    out.ops.push(cursor(self.cursor));
                } else {
                    if !visual {
                        self.anchor = self.cursor;
                    }
                    self.mode = mode;
                    out.ops.push(self.visual_select(text));
                }
                self.reset_pending();
            }
            "o" if visual => {
                std::mem::swap(&mut self.anchor, &mut self.cursor);
                out.ops.push(self.visual_select(text));
            }
            _ if visual => self.visual_command(key, ctx, out),
            _ => return self.normal_command(key, ctx, out),
        }
        false
    }
}

fn cursor(at: usize) -> Op {
    Op::Select {
        anchor: at,
        head: at,
    }
}

/// The text in small letters, capitals, or each the other way round. `ß` has two capitals.
fn change_case(op: Operator, text: &str) -> String {
    match op {
        Operator::Lower => text.to_lowercase(),
        Operator::Upper => text.to_uppercase(),
        _ => text
            .chars()
            .flat_map(|c| {
                if c.is_uppercase() {
                    c.to_lowercase().collect::<Vec<_>>()
                } else {
                    c.to_uppercase().collect()
                }
            })
            .collect(),
    }
}
