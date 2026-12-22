//! Vim and Emacs keys (Settings › Editor › Keys, 2.8's `editorKeymap`): a keystroke interceptor
//! that runs before the key bindings and turns keys into the view's own commands. Vim's state
//! machine is `crate::vim`; Emacs is a table of keys here. The text is only ever changed through
//! `edit`, `undo`, the clipboard commands and typing, as any other command does.

use gpui::{
    App, ClipboardItem, Context, Global, IntoElement, Keystroke, ParentElement, Styled, Window,
    div, prelude::FluentBuilder as _, px,
};
use spectrum_core::AppSettings;
use spectrum_core::settings::EditorKeymap;
use spectrum_theme::{RADIUS_CONTROL, SpectrumTheme};
use spectrum_ui::i18n::editor::Key as T;
use spectrum_ui::{tr, tr_fill};

use super::EditorView;
use super::movement::{Motion, word_after};
use crate::vim::{Ctx, Op, Vim, VimMode};
use crate::{Edit, EditKind, Selection, SelectionSet, Transaction};

/// Which keys the editor speaks: a GPUI global, set from settings (Standard until then).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyMode {
    #[default]
    Standard,
    Vim,
    Emacs,
}

impl Global for KeyMode {}

impl KeyMode {
    pub fn from_settings(settings: &AppSettings) -> Self {
        match settings.editor_keymap {
            EditorKeymap::Vim => Self::Vim,
            EditorKeymap::Emacs => Self::Emacs,
            EditorKeymap::Default => Self::Standard,
        }
    }

    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

/// Emacs' mark and its `C-x` / `M-g` prefixes.
#[derive(Debug, Default)]
pub(crate) struct Emacs {
    mark: bool,
    prefix: Option<&'static str>,
    /// The last key killed text, so the next kill joins it on the clipboard.
    killing: bool,
}

/// A keystroke as the layers name it: `h`, `H`, `$`, `escape`, `ctrl-r`, `alt-f`; `None` for
/// keys with ⌘ (the app's shortcuts) and lone modifiers.
fn key_name(k: &Keystroke) -> Option<String> {
    let m = k.modifiers;
    if m.platform || m.function || k.is_modifier_key() {
        return None;
    }
    if m.alt && m.shift && (k.key == "," || k.key == ".") {
        return Some(if k.key == "," { "alt-<" } else { "alt->" }.into());
    }
    if m.control || m.alt {
        let mut name = String::new();
        if m.control {
            name.push_str("ctrl-");
        }
        if m.alt {
            name.push_str("alt-");
        }
        if m.shift {
            name.push_str("shift-");
        }
        name.push_str(&k.key);
        return Some(name);
    }
    match &k.key_char {
        Some(text) if !text.is_empty() && !text.chars().any(char::is_control) => Some(text.clone()),
        _ if k.key == "space" => Some(" ".into()),
        _ if k.key.chars().count() == 1 => Some(if m.shift {
            k.key.to_uppercase()
        } else {
            k.key.clone()
        }),
        _ => Some(k.key.clone()),
    }
}

impl EditorView {
    /// Vim's mode, when Vim's keys are on.
    pub fn vim_mode(&self) -> Option<VimMode> {
        self.vim.as_ref().map(Vim::mode)
    }

    /// Normal mode draws a block cursor over the character.
    pub(crate) fn block_cursor(&self) -> bool {
        self.vim_mode() == Some(VimMode::Normal)
    }

    /// Text input goes to Vim in Normal and Visual mode, so an input method never takes `j`.
    pub(crate) fn takes_text(&self) -> bool {
        !matches!(
            self.vim_mode(),
            Some(VimMode::Normal | VimMode::Visual | VimMode::VisualLine)
        )
    }

    /// Escape then Tab (or Shift-Tab) moves the focus out of the editor instead of indenting,
    /// as `CodeMirror`'s tab-focus mode for one key: 2.8's way out for keyboard users.
    fn escape_then_tab(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.focus_handle.is_focused(window) {
            return false;
        }
        let m = keystroke.modifiers;
        let plain = !(m.control || m.alt || m.platform || m.function);
        let escaped = std::mem::take(&mut self.escaped);
        if keystroke.key == "escape" && plain && !m.shift {
            self.escaped = true;
            return false;
        }
        if escaped && keystroke.key == "tab" && plain {
            if m.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            return true;
        }
        false
    }

    /// Every keystroke in the window comes here first; the focused editor in Vim or Emacs mode
    /// keeps the ones it uses from the key bindings and the input handler.
    pub(crate) fn intercept(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.escape_then_tab(keystroke, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.popover_key(keystroke, window, cx) {
            cx.stop_propagation();
            return;
        }
        let mode = KeyMode::get(cx);
        if mode != KeyMode::Vim && self.vim.take().is_some() {
            cx.notify();
        }
        if mode == KeyMode::Standard || !self.focus_handle.is_focused(window) {
            return;
        }
        let Some(key) = key_name(keystroke) else {
            return;
        };
        let used = match mode {
            KeyMode::Vim => self.vim_key(&key, window, cx),
            KeyMode::Emacs => self.emacs_key(&key, window, cx),
            KeyMode::Standard => false,
        };
        if used {
            cx.stop_propagation();
        }
    }

    /// Up, Down, Page Up/Down, Return, Tab and Escape go to an open completion list or fix menu
    /// first; any other key closes the hover.
    fn popover_key(&mut self, k: &Keystroke, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.focus_handle.is_focused(window) || k.is_modifier_key() {
            return false;
        }
        self.hide_hover(cx);
        if k.modifiers.modified() {
            return false;
        }
        let key = k.key.as_str();
        self.fixes_key(key, cx) || self.completion_key(key, cx)
    }

    fn vim_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut vim = self.vim.take().unwrap_or_default();
        let text = self.document.read(cx).buffer().text();
        let Selection { anchor, head } = self.selections.primary();
        let ctx = Ctx {
            text: &text,
            anchor,
            cursor: head,
            clipboard: cx.read_from_clipboard().and_then(|c| c.text()),
            page: self.screen_lines,
        };
        let outcome = vim.key(key, &ctx);
        self.vim = Some(vim);
        for op in outcome.ops {
            self.vim_op(op, window, cx);
        }
        if !outcome.replay.is_empty() {
            self.set_replaying(true);
            for key in &outcome.replay {
                self.vim_key(key, window, cx);
            }
            self.set_replaying(false);
        }
        cx.notify();
        outcome.consumed
    }

    /// After the mouse selected: the mode on the pill is Visual for text, Normal for a click.
    pub(crate) fn vim_follows_mouse(&mut self, cx: &mut Context<Self>) {
        let Some(vim) = self.vim.as_mut() else {
            return;
        };
        let Selection { anchor, head } = self.selections.primary();
        vim.follow(&Ctx {
            text: &self.document.read(cx).buffer().text(),
            anchor,
            cursor: head,
            clipboard: None,
            page: self.screen_lines,
        });
        cx.notify();
    }

    fn set_replaying(&mut self, on: bool) {
        if let Some(vim) = self.vim.as_mut() {
            vim.set_replaying(on);
        }
    }

    fn vim_op(&mut self, op: Op, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            Op::Select { anchor, head } => {
                self.set_selections(Selection::new(anchor, head).into(), cx);
            }
            Op::Edit { edits, cursor } => {
                let edits = edits.iter().map(|(r, t)| Edit::new(r.clone(), t)).collect();
                let tx = Transaction::new(edits)
                    .with_selections(SelectionSet::cursor(cursor))
                    .with_kind(EditKind::Other);
                self.edit_own(tx, cx);
            }
            Op::Undo | Op::Redo => {
                if op == Op::Undo {
                    self.undo(cx);
                } else {
                    self.redo(cx);
                }
                // the selection the change was made to comes back; Vim leaves the cursor at its start
                let start = self.selections.primary().start();
                self.set_selections(SelectionSet::cursor(start), cx);
            }
            Op::BeginGroup => self.document.update(cx, |d, _| {
                d.break_undo_group();
                d.begin_undo_group();
            }),
            Op::EndGroup => self.document.update(cx, |d, _| d.end_undo_group()),
            Op::Type(text) => self.type_keys(&text, cx),
            Op::Backspace => self.delete(false, false, cx),
            Op::Newline => self.newline(cx),
            Op::Clipboard(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Op::Dispatch(name) => dispatch(name, window, cx),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn emacs_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(prefix) = self.emacs.prefix.take() {
            match (prefix, key) {
                ("ctrl-x", "ctrl-s") => dispatch("spectrum::SaveFile", window, cx),
                ("ctrl-x", "u") => self.undo(cx),
                ("ctrl-x", "h") => self.select_all(cx),
                ("ctrl-x", "ctrl-x") => {
                    let s = self.selections.primary();
                    self.set_selections(Selection::new(s.head, s.anchor).into(), cx);
                }
                ("alt-g", "g" | "alt-g") => dispatch("editor::GoToLine", window, cx),
                _ => {}
            }
            cx.notify();
            return true;
        }
        let was_killing = std::mem::take(&mut self.emacs.killing);
        let extend = self.emacs.mark;
        let motion = match key {
            "ctrl-f" => Some(Motion::Right),
            "ctrl-b" => Some(Motion::Left),
            "ctrl-n" => Some(Motion::Down),
            "ctrl-p" => Some(Motion::Up),
            "alt-f" => Some(Motion::WordRight),
            "alt-b" => Some(Motion::WordLeft),
            "ctrl-a" => Some(Motion::LineStart),
            "ctrl-e" => Some(Motion::LineEnd),
            "alt-<" => Some(Motion::DocumentStart),
            "alt->" => Some(Motion::DocumentEnd),
            "ctrl-v" => Some(Motion::PageDown),
            "alt-v" => Some(Motion::PageUp),
            _ => None,
        };
        if let Some(motion) = motion {
            self.move_cursors(motion, extend, window, cx);
            return true;
        }
        match key {
            "ctrl-d" => self.delete(true, false, cx),
            "ctrl-h" => self.delete(false, false, cx),
            "ctrl-k" | "alt-d" | "alt-backspace" => {
                let buffer = self.document.read(cx).buffer();
                let head = self.selections.primary().head;
                let range = match key {
                    "ctrl-k" => {
                        let end = buffer.line_range(buffer.offset_to_point(head).line).end;
                        // at the line's end, the line break
                        if end == head {
                            head..(head + 1).min(buffer.len())
                        } else {
                            head..end
                        }
                    }
                    "alt-d" => head..word_after(buffer, head),
                    _ => super::movement::word_before(buffer, head)..head,
                };
                self.kill(range, was_killing, cx);
            }
            "ctrl-w" => {
                let range = self.selections.primary().range();
                self.kill(range, false, cx);
            }
            "alt-w" => {
                if !self.selections.primary().is_empty() {
                    self.copy(false, cx);
                }
                self.collapse_to_head(cx);
            }
            "ctrl-y" => self.paste(cx),
            "ctrl-space" | "ctrl-@" | "ctrl-shift-2" | "ctrl- " => {
                self.collapse_to_head(cx);
                self.emacs.mark = true;
                return true;
            }
            "ctrl-g" => {
                self.collapse_to_head(cx);
                if self.is_finding() {
                    self.close_find(window, cx);
                }
            }
            "ctrl-/" | "ctrl-_" | "ctrl-shift--" => self.undo(cx),
            "ctrl-x" | "alt-g" => {
                self.emacs.prefix = Some(if key == "ctrl-x" { "ctrl-x" } else { "alt-g" });
                cx.notify();
                return true;
            }
            "ctrl-s" | "ctrl-r" => {
                if self.is_finding() {
                    self.find_next(key == "ctrl-s", cx);
                } else {
                    self.deploy_find(window, cx);
                }
            }
            "ctrl-o" => {
                let head = self.selections.primary().head;
                let tx = Transaction::new(vec![Edit::new(head..head, "\n")])
                    .with_selections(SelectionSet::cursor(head));
                self.edit_own(tx, cx);
            }
            "ctrl-t" => self.transpose(cx),
            "alt-u" | "alt-l" | "alt-c" => self.case_word(key, cx),
            // the view keeps the cursor in sight already
            "ctrl-l" => {}
            _ => return false,
        }
        self.emacs.mark = false;
        true
    }

    fn collapse_to_head(&mut self, cx: &mut Context<Self>) {
        self.emacs.mark = false;
        let head = self.selections.primary().head;
        self.set_selections(SelectionSet::cursor(head), cx);
    }

    /// Cuts a range to the clipboard; straight after another kill it joins the text there.
    fn kill(&mut self, range: std::ops::Range<usize>, join: bool, cx: &mut Context<Self>) {
        if range.is_empty() {
            return;
        }
        let killed = self
            .document
            .read(cx)
            .buffer()
            .slice(range.clone())
            .to_string();
        let text = match cx.read_from_clipboard().and_then(|c| c.text()) {
            Some(before) if join => before + &killed,
            _ => killed,
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let tx = Transaction::new(vec![Edit::new(range.clone(), "")])
            .with_selections(SelectionSet::cursor(range.start));
        self.edit_own(tx, cx);
        self.emacs.killing = true;
    }

    /// `C-t`: the characters either side of the cursor change places (the two before it at a
    /// line's end), and the cursor moves on.
    fn transpose(&mut self, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let line = buffer.line_range(buffer.offset_to_point(head).line);
        let mid = if head == line.end {
            super::movement::before(buffer, head)
        } else {
            head
        };
        let start = super::movement::before(buffer, mid);
        let end = super::movement::after(buffer, mid);
        if start < line.start || start == mid || end == mid || end > line.end {
            return;
        }
        let (a, b) = (
            buffer.slice(start..mid).to_string(),
            buffer.slice(mid..end).to_string(),
        );
        let tx = Transaction::new(vec![Edit::new(start..end, &format!("{b}{a}"))])
            .with_selections(SelectionSet::cursor(end));
        self.edit_own(tx, cx);
    }

    /// `M-u` `M-l` `M-c`: the word after the cursor in capitals, small letters, or capitalised.
    fn case_word(&mut self, key: &str, cx: &mut Context<Self>) {
        let buffer = self.document.read(cx).buffer();
        let head = self.selections.primary().head;
        let end = word_after(buffer, head);
        let word = buffer.slice(head..end).to_string();
        let changed = match key {
            "alt-u" => word.to_uppercase(),
            "alt-l" => word.to_lowercase(),
            _ => {
                let mut seen = false;
                word.chars()
                    .map(|c| {
                        if c.is_alphanumeric() && !seen {
                            seen = true;
                            c.to_uppercase().collect::<String>()
                        } else {
                            c.to_lowercase().collect()
                        }
                    })
                    .collect()
            }
        };
        let tx = Transaction::new(vec![Edit::new(head..end, &changed)])
            .with_selections(SelectionSet::cursor(head + changed.len()));
        self.edit_own(tx, cx);
    }

    /// The mode pill over the editor's bottom right: Vim's mode with what is pending or typed
    /// after `:`, or Emacs' prefix and mark. Calm: the plan's subtle surface, a tint only behind
    /// Insert and Visual, and always the mode's name.
    pub(crate) fn mode_indicator(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let theme = cx.global::<SpectrumTheme>();
        let (label, detail, tint) = if let Some(vim) = &self.vim {
            let tint = match vim.mode() {
                VimMode::Normal => None,
                VimMode::Insert => Some((theme.accent_soft, theme.accent)),
                VimMode::Visual | VimMode::VisualLine => Some((theme.purple_soft, theme.purple)),
            };
            let detail = vim.message.as_ref().map_or_else(
                || vim.pending(),
                |(key, named)| tr_fill(cx, *key, &[("command", named), ("pattern", named)]),
            );
            (tr(cx, vim.mode().label()), detail, tint)
        } else if KeyMode::get(cx) == KeyMode::Emacs {
            let detail = match (self.emacs.prefix, self.emacs.mark) {
                (Some(p), _) => format!("{}-", p.replace("ctrl-", "C-").replace("alt-", "M-")),
                (None, true) => tr(cx, T::EmacsMarkSet).into(),
                (None, false) => return None,
            };
            ("Emacs", detail, None)
        } else {
            return None;
        };
        let (bg, fg) = tint.unwrap_or((theme.bg_subtle, theme.text_secondary));
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(22.))
                .px(px(10.))
                .rounded(px(RADIUS_CONTROL))
                .bg(bg)
                .border_1()
                .border_color(theme.border)
                .text_size(px(11.))
                .child(div().whitespace_nowrap().text_color(fg).child(label))
                .when(!detail.is_empty(), |d| {
                    d.child(
                        div()
                            .font_family(spectrum_theme::editor_font_family())
                            .text_color(theme.text_secondary)
                            .child(detail),
                    )
                }),
        )
    }
}

/// Dispatches an action by name to the focused element, if an action of that name exists.
fn dispatch(name: &str, window: &mut Window, cx: &mut App) {
    match cx.build_action(name, None) {
        Ok(action) => window.dispatch_action(action, cx),
        Err(err) => tracing::debug!(name, %err, "no such action"),
    }
}
